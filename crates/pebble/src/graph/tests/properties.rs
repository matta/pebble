//! Property tests for [`TaskGraph`] semantics, traversal, and ordering invariants.

use super::super::*;
use crate::models::{Priority, TaskFrontmatter, TaskStatus};
use proptest::prelude::*;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::result::Result as StdResult;

mod ordering_props;
mod semantics;

const MAX_NODES: usize = 12;

/// Number of distinct IDs that dangling needs can name.
const MISSING_IDS: usize = 3;

#[derive(Clone, Debug)]
enum Edge {
    Node(usize),
    Dangling(usize),
}

#[derive(Clone, Debug)]
struct SpecNode {
    status: TaskStatus,
    priority: Option<u32>,
    created_at_bucket: Option<i64>,
    needs: Vec<Edge>,
}

#[derive(Clone, Debug)]
struct DuplicateSpec {
    target_idx: usize,
    needs: Vec<Edge>,
}

fn arb_edge() -> impl Strategy<Value = Edge> {
    prop_oneof![
        8 => (0..MAX_NODES).prop_map(Edge::Node),
        1 => (0..MISSING_IDS).prop_map(Edge::Dangling),
    ]
}

fn arb_status() -> impl Strategy<Value = TaskStatus> {
    prop::sample::select(vec![
        TaskStatus::todo(),
        TaskStatus::in_progress(),
        TaskStatus::done(),
        TaskStatus::canceled(),
    ])
}

fn arb_spec_node() -> impl Strategy<Value = SpecNode> {
    (
        arb_status(),
        prop::option::of(0..=4u32),
        prop::option::of(0..4i64),
        prop::collection::vec(arb_edge(), 0..=4),
    )
        .prop_map(|(status, priority, created_at_bucket, needs)| SpecNode {
            status,
            priority,
            created_at_bucket,
            needs,
        })
}

fn arb_graph_spec() -> impl Strategy<Value = Vec<SpecNode>> {
    prop::collection::vec(arb_spec_node(), 1..=MAX_NODES)
}

fn arb_duplicate_specs() -> impl Strategy<Value = Vec<DuplicateSpec>> {
    prop::collection::vec(
        (0..MAX_NODES, prop::collection::vec(arb_edge(), 0..=3))
            .prop_map(|(target_idx, needs)| DuplicateSpec { target_idx, needs }),
        1..=3,
    )
}

fn node_id(index: usize) -> String {
    format!("t{index}")
}

fn missing_id(index: usize) -> String {
    format!("missing-{index}")
}

fn resolve_needs(needs: &[Edge], node_count: usize) -> BTreeSet<String> {
    needs
        .iter()
        .map(|edge| match edge {
            Edge::Node(k) => node_id(k % node_count),
            Edge::Dangling(d) => missing_id(*d),
        })
        .collect()
}

fn bucket_datetime(bucket: Option<i64>) -> Option<DateTime<Utc>> {
    bucket.and_then(|b| DateTime::from_timestamp(1_700_000_000 + b * 3_600, 0))
}

fn build_node(
    id: String,
    status: TaskStatus,
    priority: Option<u32>,
    created_at_bucket: Option<i64>,
    needs: BTreeSet<String>,
) -> TaskNode {
    TaskNode::new(
        PathBuf::from(format!("{id}.md")),
        TaskFrontmatter {
            id: id.clone(),
            title: id,
            status,
            priority: priority.and_then(Priority::new),
            created_at: bucket_datetime(created_at_bucket),
            modified_at: None,
            resolved_at: None,
            needs,
            tags: BTreeSet::new(),
            extra: BTreeMap::new(),
        },
        String::new(),
    )
}

fn build_nodes_vec(specs: &[SpecNode]) -> Vec<TaskNode> {
    let n = specs.len();
    specs
        .iter()
        .enumerate()
        .map(|(i, s)| {
            build_node(
                node_id(i),
                s.status,
                s.priority,
                s.created_at_bucket,
                resolve_needs(&s.needs, n),
            )
        })
        .collect()
}

fn build_graph(specs: &[SpecNode]) -> TaskGraph {
    let nodes = build_nodes_vec(specs)
        .into_iter()
        .map(|node| (node.frontmatter.id.clone(), node))
        .collect();
    TaskGraph::new(nodes)
}

/// Computes transitive closure via Floyd-Warshall on an adjacency matrix.
fn floyd_warshall(adj: &[Vec<bool>]) -> Vec<Vec<bool>> {
    let n = adj.len();
    let mut reach = adj.to_vec();
    for k in 0..n {
        for i in 0..n {
            if !reach[i][k] {
                continue;
            }
            for j in 0..n {
                reach[i][j] = reach[i][j] || reach[k][j];
            }
        }
    }
    reach
}

/// Builds the `dep -> dependent` adjacency matrix for the given node collection.
fn dep_adj_matrix(ids: &[String], nodes: &[&TaskNode]) -> Vec<Vec<bool>> {
    let id_to_idx: HashMap<&str, usize> = ids
        .iter()
        .enumerate()
        .map(|(i, id)| (id.as_str(), i))
        .collect();
    let mut adj = vec![vec![false; ids.len()]; ids.len()];
    for node in nodes {
        if let Some(&to) = id_to_idx.get(node.frontmatter.id.as_str()) {
            for dep in &node.frontmatter.needs {
                if let Some(&from) = id_to_idx.get(dep.as_str()) {
                    adj[from][to] = true;
                }
            }
        }
    }
    adj
}

/// Builds the `dep -> dependent` matrix restricted to edges entering actionable nodes.
fn actionable_downstream_adj(graph: &TaskGraph, ids: &[String]) -> Vec<Vec<bool>> {
    let id_to_idx: HashMap<&str, usize> = ids
        .iter()
        .enumerate()
        .map(|(i, id)| (id.as_str(), i))
        .collect();
    let mut adj = vec![vec![false; ids.len()]; ids.len()];
    for node in graph.nodes.values() {
        if !node.frontmatter.status.is_actionable() {
            continue;
        }
        if let Some(&to) = id_to_idx.get(node.frontmatter.id.as_str()) {
            for dep in &node.frontmatter.needs {
                if let Some(&from) = id_to_idx.get(dep.as_str()) {
                    adj[from][to] = true;
                }
            }
        }
    }
    adj
}

fn sorted_ids(graph: &TaskGraph) -> Vec<String> {
    graph.nodes.keys().cloned().collect()
}

fn subset_nodes_by_mask(graph: &TaskGraph, mask: u16) -> Vec<&TaskNode> {
    graph
        .nodes
        .values()
        .enumerate()
        .filter(|(i, _)| (mask & (1u16 << i)) != 0)
        .map(|(_, node)| node)
        .collect()
}

fn node_sort_key<'a>(
    graph: &TaskGraph,
    node: &'a TaskNode,
) -> (
    PriorityRank,
    PriorityRank,
    Reverse<usize>,
    DateTime<Utc>,
    &'a str,
) {
    let id = node.frontmatter.id.as_str();
    (
        graph.effective_priority_for_task(id),
        PriorityRank::for_node(node),
        Reverse(graph.count_blocking(id)),
        node.frontmatter.created_at.unwrap_or_else(default_datetime),
        id,
    )
}

fn assert_sccs_match_oracle(
    ids: &[String],
    adj: &[Vec<bool>],
    scc_data: &ordering::SccData,
) -> StdResult<(), TestCaseError> {
    let reach = floyd_warshall(adj);
    let mut seen: HashSet<&str> = HashSet::new();
    let id_to_idx: HashMap<&str, usize> = ids
        .iter()
        .enumerate()
        .map(|(i, id)| (id.as_str(), i))
        .collect();

    for (scc_idx, scc) in scc_data.sccs.iter().enumerate() {
        prop_assert!(!scc.is_empty());
        for id in scc {
            prop_assert!(seen.insert(id.as_str()));
            prop_assert!(id_to_idx.contains_key(id.as_str()));
            prop_assert_eq!(scc_data.index.get(id), Some(&scc_idx));
        }
        let expected_cycle = scc.len() > 1 || {
            let idx = id_to_idx[scc[0].as_str()];
            adj[idx][idx]
        };
        prop_assert_eq!(scc_data.is_cycle(scc), expected_cycle);
    }

    prop_assert_eq!(seen.len(), ids.len());
    prop_assert_eq!(scc_data.index.len(), ids.len());
    for (i, id_i) in ids.iter().enumerate() {
        for (j, id_j) in ids.iter().enumerate() {
            let same_scc = scc_data.index[id_i] == scc_data.index[id_j];
            let mutually_reachable = i == j || (reach[i][j] && reach[j][i]);
            prop_assert_eq!(same_scc, mutually_reachable);
        }
    }
    Ok(())
}

fn assert_graphs_equal(actual: &TaskGraph, expected: &TaskGraph) -> StdResult<(), TestCaseError> {
    let ids = sorted_ids(expected);
    prop_assert_eq!(sorted_ids(actual), ids.clone());
    for id in &ids {
        prop_assert_eq!(actual.is_ready(id), expected.is_ready(id));
        prop_assert_eq!(actual.blocked_by(id), expected.blocked_by(id));
        prop_assert_eq!(actual.blocking(id), expected.blocking(id));
        prop_assert_eq!(actual.count_blocking(id), expected.count_blocking(id));
        prop_assert_eq!(
            actual.effective_priority_for_task(id),
            expected.effective_priority_for_task(id)
        );
    }
    let actual_next: Vec<&str> = actual
        .get_next_tasks()
        .into_iter()
        .map(|n| n.frontmatter.id.as_str())
        .collect();
    let expected_next: Vec<&str> = expected
        .get_next_tasks()
        .into_iter()
        .map(|n| n.frontmatter.id.as_str())
        .collect();
    prop_assert_eq!(actual_next, expected_next);

    let actual_order = actual
        .default_order(actual.nodes.values().collect())
        .map_err(|e| TestCaseError::fail(e.to_string()))?;
    let expected_order = expected
        .default_order(expected.nodes.values().collect())
        .map_err(|e| TestCaseError::fail(e.to_string()))?;
    let a_ids: Vec<&str> = actual_order
        .into_iter()
        .map(|n| n.frontmatter.id.as_str())
        .collect();
    let e_ids: Vec<&str> = expected_order
        .into_iter()
        .map(|n| n.frontmatter.id.as_str())
        .collect();
    prop_assert_eq!(a_ids, e_ids);
    Ok(())
}
