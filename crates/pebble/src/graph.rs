use crate::models::{TaskNode, default_datetime};
use chrono::{DateTime, Utc};
use color_eyre::eyre::Result;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::Path;

pub(crate) mod loader;
mod ordering;

pub(crate) use loader::scan_tasks_dir;

/// Composite sort key for ordering tasks in `pebble next` output.
///
/// Fields are compared lexicographically: effective priority first, then base
/// priority, then downstream blocking count, then creation time, then ID.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
struct NodeKey {
    /// Effective priority used by dynamic scoring.
    effective_priority: PriorityRank,
    /// Explicit task priority with unset values sorted last.
    base_priority: PriorityRank,
    /// Descending blocking count (wrapped in [`Reverse`] so `Ord` sorts highest first).
    blocking_count: Reverse<usize>,
    /// Creation timestamp, used as a tiebreaker after priority.
    created_at: DateTime<Utc>,
    /// Task ID, used as the final deterministic tiebreaker.
    id: String,
}

impl NodeKey {
    /// Builds the composite sort key for `node` using pre-computed scoring maps.
    ///
    /// Falls back to a blocking count of `0`, the node's own base priority, and
    /// [`default_datetime`] when an entry or timestamp is absent.
    pub(super) fn for_node(
        node: &TaskNode,
        blocking_counts: &HashMap<String, usize>,
        effective_priorities: &HashMap<String, PriorityRank>,
    ) -> Self {
        let blocking_count = *blocking_counts.get(&node.frontmatter.id).unwrap_or(&0);
        let base_priority = PriorityRank::for_node(node);
        let effective_priority = *effective_priorities
            .get(&node.frontmatter.id)
            .unwrap_or(&base_priority);
        let created_at = node.frontmatter.created_at.unwrap_or_else(default_datetime);

        Self {
            effective_priority,
            base_priority,
            blocking_count: Reverse(blocking_count),
            created_at,
            id: node.frontmatter.id.clone(),
        }
    }
}

/// Internal ranking key for priorities.
///
/// `Set` values sort before `Unset`, and among `Set` values lower numbers sort first.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub(super) enum PriorityRank {
    Set(u32),
    Unset,
}

impl PriorityRank {
    /// Returns the base priority ranking key for `node`.
    pub(super) fn for_node(node: &TaskNode) -> Self {
        node.frontmatter
            .priority
            .map(u32::from)
            .map(Self::Set)
            .unwrap_or(Self::Unset)
    }
}

/// In-memory task graph with forward nodes and a reverse dependency index.
pub struct TaskGraph {
    pub nodes: BTreeMap<String, TaskNode>,
    /// Maps a task ID to the sorted set of task IDs that depend on it.
    blocking: BTreeMap<String, BTreeSet<String>>,
    /// IDs that appeared in multiple task files during load.
    pub duplicate_ids: HashSet<String>,
}

impl TaskGraph {
    /// Builds a graph from a directory of task files, failing closed on any load error or duplicate ID.
    ///
    /// Scans `tasks_dir` and all subdirectories for Markdown (`.md`, case-insensitive) files.
    /// Every detected `*.md` file must be readable UTF-8 with valid frontmatter and a unique task ID.
    ///
    /// # Errors
    ///
    /// Returns an error if `tasks_dir` does not exist or is not a directory, if any `*.md` file
    /// cannot be read or parsed, or if duplicate task IDs are found across files.
    pub fn load_from_dir(tasks_dir: &Path) -> Result<Self> {
        let scan = scan_tasks_dir(tasks_dir)?;
        if !scan.errors.is_empty() || !scan.duplicates.is_empty() {
            return Err(loader::format_load_failure(&scan));
        }

        Ok(Self::new(scan.unique_nodes))
    }

    /// Creates a TaskGraph from an existing map of nodes, precomputing reverse indices.
    pub fn new(nodes: BTreeMap<String, TaskNode>) -> Self {
        Self::new_with_duplicates(nodes, HashSet::new())
    }

    /// Creates a new [`TaskGraph`] from a map of nodes, computing the reverse dependency index.
    ///
    /// This constructor performs the following:
    /// 1. Stores the provided `nodes` map.
    /// 2. Iterates over all nodes to build the `blocking` index (a map from dependency ID to
    ///    dependent task IDs).
    /// 3. Stores the set of `duplicate_ids` for later validation or reporting.
    ///
    /// # Arguments
    ///
    /// * `nodes` - A map where keys are task IDs and values are the parsed [`TaskNode`]s.
    /// * `duplicate_ids` - A set of task IDs that were found in multiple files during loading.
    pub fn new_with_duplicates(
        nodes: BTreeMap<String, TaskNode>,
        duplicate_ids: HashSet<String>,
    ) -> Self {
        let mut blocking: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();

        for (id, node) in &nodes {
            for dep_id in &node.frontmatter.needs {
                blocking
                    .entry(dep_id.clone())
                    .or_default()
                    .insert(id.clone());
            }
        }

        Self {
            nodes,
            blocking,
            duplicate_ids,
        }
    }

    /// Adds or replaces `written` tasks and rebuilds the reverse dependency index.
    pub(crate) fn with_written(mut self, written: Vec<TaskNode>) -> Self {
        let written = written
            .into_iter()
            .map(|node| (node.frontmatter.id.clone(), node));
        self.nodes.extend(written);
        Self::new_with_duplicates(self.nodes, self.duplicate_ids)
    }

    /// Returns true if the given ID was found in multiple files.
    pub fn is_duplicate_id(&self, task_id: &str) -> bool {
        self.duplicate_ids.contains(task_id)
    }

    /// Determines if a task is "ready" to be worked on.
    ///
    /// A task is considered ready if it satisfies all of the following conditions:
    /// 1. Its status is actionable (i.e., [`crate::models::TaskStatus::todo()`] or [`crate::models::TaskStatus::in_progress()`]).
    /// 2. It has no missing dependencies (all tasks in `needs` exist in the graph).
    /// 3. All its dependencies are in a terminal state (i.e., [`crate::models::TaskStatus::done()`] or [`crate::models::TaskStatus::canceled()`]).
    pub fn is_ready(&self, task_id: &str) -> bool {
        let Some(node) = self.nodes.get(task_id) else {
            return false;
        };

        if !node.frontmatter.status.is_actionable() {
            return false;
        }

        for dep_id in &node.frontmatter.needs {
            if let Some(dep_node) = self.nodes.get(dep_id) {
                if !dep_node.frontmatter.status.is_closed() {
                    return false; // Dep is not in terminal state
                }
            } else {
                return false; // Dep is dangling (missing)
            }
        }

        true
    }

    /// Returns the IDs in `task_id`'s `needs` that are missing or not in a terminal state,
    /// deduplicated while preserving first-appearance order from `needs`.
    ///
    /// Returns an empty vector if `task_id` does not exist in the graph.
    pub fn blocked_by(&self, task_id: &str) -> Vec<String> {
        let Some(node) = self.nodes.get(task_id) else {
            return Vec::new();
        };

        let mut seen = HashSet::new();
        node.frontmatter
            .needs
            .iter()
            .filter_map(|dep_id| {
                let is_blocking = self
                    .nodes
                    .get(dep_id)
                    .is_none_or(|dep_node| !dep_node.frontmatter.status.is_closed());
                if is_blocking && seen.insert(dep_id.as_str()) {
                    Some(dep_id.clone())
                } else {
                    None
                }
            })
            .collect()
    }

    /// Returns the sorted, deduplicated IDs of direct actionable dependents whose `needs` include
    /// `task_id`.
    ///
    /// Terminal dependents are excluded because concluded work cannot be blocked.
    pub fn blocking(&self, task_id: &str) -> Vec<String> {
        self.blocking
            .get(task_id)
            .into_iter()
            .flat_map(|ids| ids.iter())
            .filter(|dep_id| {
                self.nodes
                    .get(*dep_id)
                    .is_some_and(|dep_node| dep_node.frontmatter.status.is_actionable())
            })
            .cloned()
            .collect()
    }

    /// Returns the number of downstream non-terminal tasks (transitively) blocked by the given task.
    /// Uses a DFS to count unique reachable tasks while excluding the task itself.
    pub fn count_blocking(&self, task_id: &str) -> usize {
        let mut visited = HashSet::new();
        let mut stack = vec![task_id.to_string()];
        let mut count = 0;

        visited.insert(task_id.to_string());

        while let Some(current) = stack.pop() {
            if let Some(downstream_ids) = self.blocking.get(&current) {
                for downstream_id in downstream_ids {
                    if !visited.insert(downstream_id.clone()) {
                        continue;
                    }

                    let Some(node) = self.nodes.get(downstream_id) else {
                        continue;
                    };

                    if node.frontmatter.status.is_actionable() {
                        count += 1;
                        stack.push(downstream_id.clone());
                    }
                }
            }
        }

        count
    }

    /// Returns the minimum base priority among actionable transitive downstream dependents.
    ///
    /// Traversal follows reverse `needs` edges, excludes the task itself, and only
    /// includes actionable (`todo` / `in_progress`) tasks. Terminal dependents stop
    /// traversal for that branch, matching transitive blocking semantics.
    fn downstream_min_priority(&self, task_id: &str) -> PriorityRank {
        let mut visited: HashSet<&str> = HashSet::new();
        let mut stack = vec![task_id];
        let mut min_priority = PriorityRank::Unset;

        visited.insert(task_id);

        while let Some(current) = stack.pop() {
            if let Some(downstream_ids) = self.blocking.get(current) {
                for downstream_id in downstream_ids {
                    if !visited.insert(downstream_id.as_str()) {
                        continue;
                    }

                    let Some(node) = self.nodes.get(downstream_id.as_str()) else {
                        continue;
                    };

                    if node.frontmatter.status.is_actionable() {
                        min_priority = min_priority.min(PriorityRank::for_node(node));
                        stack.push(downstream_id.as_str());
                    }
                }
            }
        }

        min_priority
    }

    /// Returns effective priority for a task ID.
    pub(super) fn effective_priority_for_task(&self, task_id: &str) -> PriorityRank {
        let Some(node) = self.nodes.get(task_id) else {
            return PriorityRank::Unset;
        };

        let base = PriorityRank::for_node(node);
        let downstream_min = self.downstream_min_priority(task_id);
        base.min(downstream_min)
    }

    /// Order tasks by dependency-aware default sort
    /// (topology, effective priority, base priority, blocking, time, id).
    pub fn default_order<'a>(&'a self, nodes: Vec<&'a TaskNode>) -> Result<Vec<&'a TaskNode>> {
        ordering::default_order(self, nodes)
    }

    /// Returns a list of tasks that are ready to be worked on.
    ///
    /// The returned tasks are those that satisfy [`TaskGraph::is_ready`] and are sorted
    /// using Dynamic Scoring. The sort order is determined by:
    /// 1. Effective priority (ascending).
    /// 2. Base priority (ascending, with unset priority sorting last).
    /// 3. Number of downstream blocked tasks (descending).
    /// 4. Creation time (ascending).
    /// 5. Task ID (lexicographical tie-breaker).
    pub fn get_next_tasks(&self) -> Vec<&TaskNode> {
        let mut ready_tasks: Vec<&TaskNode> = self
            .nodes
            .values()
            .filter(|n| self.is_ready(&n.frontmatter.id))
            .collect();

        // Compute `blocking` counts ahead of sorting to avoid O(N^2) sorting overhead.
        let blocking_counts: HashMap<String, usize> = ready_tasks
            .iter()
            .map(|n| {
                (
                    n.frontmatter.id.clone(),
                    self.count_blocking(&n.frontmatter.id),
                )
            })
            .collect();

        let effective_priorities: HashMap<String, PriorityRank> = ready_tasks
            .iter()
            .map(|n| {
                (
                    n.frontmatter.id.clone(),
                    self.effective_priority_for_task(&n.frontmatter.id),
                )
            })
            .collect();

        let mut keys: HashMap<String, NodeKey> = HashMap::new();
        for node in &ready_tasks {
            keys.insert(
                node.frontmatter.id.clone(),
                NodeKey::for_node(node, &blocking_counts, &effective_priorities),
            );
        }

        ready_tasks.sort_by(|a, b| {
            let key_a = &keys[&a.frontmatter.id];
            let key_b = &keys[&b.frontmatter.id];
            key_a.cmp(key_b)
        });

        ready_tasks
    }

    /// Computes strongly connected components (SCCs) across an arbitrary slice/iterator of nodes,
    /// including duplicate-ID copies so cycle diagnostics never hide cycles involving duplicates.
    pub(crate) fn compute_sccs_for_nodes<'a>(
        nodes: impl IntoIterator<Item = &'a TaskNode>,
    ) -> ordering::SccData {
        let collected: Vec<&TaskNode> = nodes.into_iter().collect();
        let mut included: HashSet<String> = HashSet::new();
        for node in &collected {
            included.insert(node.frontmatter.id.clone());
        }
        let mut ids: Vec<String> = included.iter().cloned().collect();
        ids.sort();

        let mut adjacency: ordering::Adjacency = HashMap::new();
        for id in &ids {
            adjacency.entry(id.clone()).or_default();
        }
        for node in collected {
            for dep in &node.frontmatter.needs {
                if included.contains(dep) {
                    adjacency
                        .entry(dep.clone())
                        .or_default()
                        .push(node.frontmatter.id.clone());
                }
            }
        }
        for edges in adjacency.values_mut() {
            edges.sort();
            edges.dedup();
        }

        ordering::compute_sccs(&ids, adjacency)
    }
}

#[cfg(test)]
mod tests;
