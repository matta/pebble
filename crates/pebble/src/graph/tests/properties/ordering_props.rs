//! Property tests for ordering, `with_written` equivalence, and monotonicity invariants.

use super::*;

proptest! {
    #[test]
    fn default_order_is_independent_of_input_order(
        specs in arb_graph_spec(),
        mask in 0u16..(1u16 << MAX_NODES),
        rotate in 0usize..MAX_NODES,
    ) {
        let graph = build_graph(&specs);
        let subset_nodes = subset_nodes_by_mask(&graph, mask);

        let ordered = graph
            .default_order(subset_nodes.clone())
            .map_err(|e| TestCaseError::fail(e.to_string()))?;
        let ordered_ids: Vec<&str> = ordered
            .iter()
            .map(|node| node.frontmatter.id.as_str())
            .collect();

        let mut permuted = subset_nodes;
        permuted.reverse();
        if !permuted.is_empty() {
            let shift = rotate % permuted.len();
            permuted.rotate_left(shift);
        }
        let permuted_ordered = graph
            .default_order(permuted)
            .map_err(|e| TestCaseError::fail(e.to_string()))?;
        let permuted_ids: Vec<&str> = permuted_ordered
            .iter()
            .map(|node| node.frontmatter.id.as_str())
            .collect();
        prop_assert_eq!(permuted_ids, ordered_ids);
    }

    #[test]
    fn default_order_respects_topology_and_cycle_grouping(
        specs in arb_graph_spec(),
        mask in 0u16..(1u16 << MAX_NODES),
    ) {
        let graph = build_graph(&specs);
        let subset_nodes = subset_nodes_by_mask(&graph, mask);
        let ordered = graph
            .default_order(subset_nodes.clone())
            .map_err(|e| TestCaseError::fail(e.to_string()))?;
        let ordered_ids: Vec<&str> = ordered
            .iter()
            .map(|node| node.frontmatter.id.as_str())
            .collect();

        let expected_set: HashSet<&str> = subset_nodes
            .iter()
            .map(|node| node.frontmatter.id.as_str())
            .collect();
        let actual_set: HashSet<&str> = ordered_ids.iter().copied().collect();
        prop_assert_eq!(ordered_ids.len(), subset_nodes.len());
        prop_assert_eq!(actual_set, expected_set);

        let pos: HashMap<&str, usize> = ordered_ids
            .iter()
            .enumerate()
            .map(|(i, id)| (*id, i))
            .collect();
        let scc_data = TaskGraph::compute_sccs_for_nodes(subset_nodes.clone());

        for node in &subset_nodes {
            for dep in &node.frontmatter.needs {
                if let (Some(&p_dep), Some(&p_node)) =
                    (pos.get(dep.as_str()), pos.get(node.frontmatter.id.as_str()))
                    && scc_data.index[dep.as_str()] != scc_data.index[node.frontmatter.id.as_str()]
                {
                    prop_assert!(p_dep < p_node);
                }
            }
        }

        for scc in &scc_data.sccs {
            let mut positions: Vec<usize> = scc.iter().map(|id| pos[id.as_str()]).collect();
            positions.sort();
            let first = positions[0];
            let expected_span: Vec<usize> = (first..first + scc.len()).collect();
            prop_assert_eq!(positions, expected_span);

            if scc_data.is_cycle(scc) {
                let slice_keys: Vec<(DateTime<Utc>, &str)> = ordered[first..first + scc.len()]
                    .iter()
                    .map(|n| {
                        (
                            n.frontmatter.created_at.unwrap_or_else(default_datetime),
                            n.frontmatter.id.as_str(),
                        )
                    })
                    .collect();
                prop_assert!(slice_keys.windows(2).all(|w| w[0] < w[1]));
            }
        }
    }

    #[test]
    fn default_order_breaks_scc_ties_by_min_node_key(
        specs in arb_graph_spec(),
        mask in 0u16..(1u16 << MAX_NODES),
    ) {
        let graph = build_graph(&specs);
        let subset_nodes = subset_nodes_by_mask(&graph, mask);
        let ordered = graph
            .default_order(subset_nodes.clone())
            .map_err(|e| TestCaseError::fail(e.to_string()))?;
        let scc_data = TaskGraph::compute_sccs_for_nodes(subset_nodes.clone());

        let mut emitted_sccs: Vec<usize> = Vec::with_capacity(scc_data.sccs.len());
        for node in &ordered {
            let scc_idx = scc_data.index[node.frontmatter.id.as_str()];
            if emitted_sccs.last() != Some(&scc_idx) {
                emitted_sccs.push(scc_idx);
            }
        }
        prop_assert_eq!(emitted_sccs.len(), scc_data.sccs.len());

        let mut scc_preds: Vec<HashSet<usize>> = vec![HashSet::new(); scc_data.sccs.len()];
        for node in &subset_nodes {
            let to_scc = scc_data.index[node.frontmatter.id.as_str()];
            for dep in &node.frontmatter.needs {
                if let Some(&from_scc) = scc_data.index.get(dep.as_str())
                    && from_scc != to_scc
                {
                    scc_preds[to_scc].insert(from_scc);
                }
            }
        }

        let expected_scc_keys: Vec<_> = scc_data
            .sccs
            .iter()
            .map(|scc| {
                scc.iter()
                    .map(|id| node_sort_key(&graph, &graph.nodes[id]))
                    .min()
            })
            .collect();

        let mut emitted_so_far: HashSet<usize> = HashSet::new();
        for (t, &u) in emitted_sccs.iter().enumerate() {
            prop_assert!(expected_scc_keys[u].is_some());
            for &v in &emitted_sccs[t + 1..] {
                if scc_preds[v].is_subset(&emitted_so_far) {
                    prop_assert!(expected_scc_keys[u] < expected_scc_keys[v]);
                }
            }
            emitted_so_far.insert(u);
        }
    }

    #[test]
    fn get_next_tasks_matches_default_order_of_ready_nodes(specs in arb_graph_spec()) {
        let graph = build_graph(&specs);
        let next = graph.get_next_tasks();
        let ready: Vec<&TaskNode> = graph
            .nodes
            .values()
            .filter(|n| graph.is_ready(&n.frontmatter.id))
            .collect();
        let ordered_ready = graph
            .default_order(ready.clone())
            .map_err(|e| TestCaseError::fail(e.to_string()))?;

        let next_ids: Vec<&str> = next.iter().map(|n| n.frontmatter.id.as_str()).collect();
        let ordered_ids: Vec<&str> = ordered_ready
            .iter()
            .map(|n| n.frontmatter.id.as_str())
            .collect();
        prop_assert_eq!(next_ids, ordered_ids);
        prop_assert_eq!(next.len(), ready.len());

        let keys: Vec<_> = next.iter().map(|n| node_sort_key(&graph, n)).collect();
        prop_assert!(keys.windows(2).all(|w| w[0] < w[1]));
    }

    #[test]
    fn with_written_matches_fresh_graph(
        specs in arb_graph_spec(),
        edits_spec in prop::collection::vec((0..(MAX_NODES + 2), arb_spec_node()), 0..=4),
    ) {
        let graph = build_graph(&specs);
        let mut fresh_nodes = graph.nodes.clone();
        let n = specs.len();
        let edits: Vec<TaskNode> = edits_spec
            .into_iter()
            .map(|(idx, s)| {
                let id = if idx < n {
                    node_id(idx)
                } else {
                    // Fills a dangling need, as `pebble add --blocks` does.
                    missing_id((idx - n) % MISSING_IDS)
                };
                build_node(
                    id,
                    s.status,
                    s.priority,
                    s.created_at_bucket,
                    resolve_needs(&s.needs, n),
                )
            })
            .collect();

        for edit in &edits {
            fresh_nodes.insert(edit.frontmatter.id.clone(), edit.clone());
        }
        let updated = graph.with_written(edits);
        let fresh = TaskGraph::new(fresh_nodes);
        assert_graphs_equal(&updated, &fresh)?;
    }

    #[test]
    fn closing_a_task_never_unreadies_other_ready_tasks(
        specs in arb_graph_spec(),
        target_idx in 0..MAX_NODES,
        close_as_done in any::<bool>(),
    ) {
        let graph = build_graph(&specs);
        let target_id = node_id(target_idx % specs.len());
        let previously_ready: Vec<String> = sorted_ids(&graph)
            .into_iter()
            .filter(|id| graph.is_ready(id))
            .collect();

        let mut closed_nodes = graph.nodes.clone();
        if let Some(node) = closed_nodes.get_mut(&target_id) {
            node.frontmatter.status = if close_as_done {
                TaskStatus::done()
            } else {
                TaskStatus::canceled()
            };
        }
        let closed_graph = TaskGraph::new(closed_nodes);
        for id in &previously_ready {
            if id != &target_id {
                prop_assert!(closed_graph.is_ready(id));
            }
        }
    }

    #[test]
    fn raising_priority_never_worsens_effective_priority(
        specs in arb_graph_spec(),
        target_idx in 0..MAX_NODES,
        new_prio in 0..=4u32,
    ) {
        let graph = build_graph(&specs);
        let ids = sorted_ids(&graph);
        let target_id = node_id(target_idx % specs.len());

        let mut urgent_nodes = graph.nodes.clone();
        if let Some(node) = urgent_nodes.get_mut(&target_id) {
            let improved = match node.frontmatter.priority {
                Some(existing) => u32::from(existing).min(new_prio),
                None => new_prio,
            };
            node.frontmatter.priority = Priority::new(improved);
        }
        let urgent_graph = TaskGraph::new(urgent_nodes);
        for id in &ids {
            prop_assert!(
                urgent_graph.effective_priority_for_task(id)
                    <= graph.effective_priority_for_task(id)
            );
        }
    }

    #[test]
    fn adding_unrelated_done_task_does_not_change_next_tasks(specs in arb_graph_spec()) {
        let graph = build_graph(&specs);
        let mut with_leaf = graph.nodes.clone();
        with_leaf.insert(
            "unrelated-done".to_string(),
            build_node(
                "unrelated-done".to_string(),
                TaskStatus::done(),
                Some(0),
                Some(0),
                BTreeSet::new(),
            ),
        );
        let leaf_graph = TaskGraph::new(with_leaf);
        let before: Vec<&str> = graph
            .get_next_tasks()
            .into_iter()
            .map(|n| n.frontmatter.id.as_str())
            .collect();
        let after: Vec<&str> = leaf_graph
            .get_next_tasks()
            .into_iter()
            .map(|n| n.frontmatter.id.as_str())
            .collect();
        prop_assert_eq!(after, before);
    }
}
