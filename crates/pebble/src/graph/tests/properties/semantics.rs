//! Property tests for SCCs, blocking/priority oracles, readiness, and derived lists.

use super::*;

proptest! {
    #[test]
    fn sccs_match_reachability_oracle(specs in arb_graph_spec()) {
        let graph = build_graph(&specs);
        let ids = sorted_ids(&graph);
        let nodes: Vec<&TaskNode> = graph.nodes.values().collect();
        let adj = dep_adj_matrix(&ids, &nodes);
        let scc_data = TaskGraph::compute_sccs_for_nodes(nodes);
        assert_sccs_match_oracle(&ids, &adj, &scc_data)?;
    }

    #[test]
    fn compute_sccs_for_nodes_handles_duplicate_ids(
        specs in arb_graph_spec(),
        dups in arb_duplicate_specs(),
    ) {
        let mut all_nodes = build_nodes_vec(&specs);
        let n = all_nodes.len();
        for dup in dups {
            let target = node_id(dup.target_idx % n);
            let needs = resolve_needs(&dup.needs, n);
            all_nodes.push(build_node(target, TaskStatus::todo(), None, None, needs));
        }

        let mut ids: Vec<String> = all_nodes
            .iter()
            .map(|node| node.frontmatter.id.clone())
            .collect();
        ids.sort();
        ids.dedup();
        let refs: Vec<&TaskNode> = all_nodes.iter().collect();
        let adj = dep_adj_matrix(&ids, &refs);
        let scc_data = TaskGraph::compute_sccs_for_nodes(refs);
        assert_sccs_match_oracle(&ids, &adj, &scc_data)?;
    }

    #[test]
    fn blocking_count_and_effective_priority_match_oracle(specs in arb_graph_spec()) {
        let graph = build_graph(&specs);
        let ids = sorted_ids(&graph);
        let adj = actionable_downstream_adj(&graph, &ids);
        let reach = floyd_warshall(&adj);

        for (i, id) in ids.iter().enumerate() {
            let node = &graph.nodes[id];
            let mut expected_count = 0usize;
            let mut expected_eff = PriorityRank::for_node(node);

            for (j, other_id) in ids.iter().enumerate() {
                if i != j && reach[i][j] {
                    let other = &graph.nodes[other_id];
                    if other.frontmatter.status.is_actionable() {
                        expected_count += 1;
                        expected_eff = expected_eff.min(PriorityRank::for_node(other));
                    }
                }
            }

            prop_assert_eq!(graph.count_blocking(id), expected_count);
            prop_assert_eq!(graph.effective_priority_for_task(id), expected_eff);
        }
    }

    #[test]
    fn blocked_by_and_blocking_match_needs(specs in arb_graph_spec()) {
        let graph = build_graph(&specs);
        let ids = sorted_ids(&graph);

        for id in &ids {
            let node = &graph.nodes[id];
            let blocked_by = graph.blocked_by(id);

            let mut expected_blocked = Vec::new();
            let mut seen = HashSet::new();
            for dep in &node.frontmatter.needs {
                let is_blocking = graph
                    .nodes
                    .get(dep)
                    .is_none_or(|d| !d.frontmatter.status.is_closed());
                if is_blocking && seen.insert(dep.as_str()) {
                    expected_blocked.push(dep.clone());
                }
            }
            prop_assert_eq!(&blocked_by, &expected_blocked);
            prop_assert_eq!(
                graph.is_ready(id),
                node.frontmatter.status.is_actionable() && blocked_by.is_empty()
            );

            let blocking = graph.blocking(id);
            prop_assert!(blocking.windows(2).all(|w| w[0] < w[1]));
            let expected_blocking: Vec<String> = ids
                .iter()
                .filter(|other_id| {
                    let other = &graph.nodes[*other_id];
                    other.frontmatter.status.is_actionable()
                        && other.frontmatter.needs.contains(id)
                })
                .cloned()
                .collect();
            prop_assert_eq!(blocking, expected_blocking);
        }
    }

    #[test]
    fn readiness_structural_invariants(
        specs in arb_graph_spec(),
        target_idx in 0..MAX_NODES,
    ) {
        let graph = build_graph(&specs);
        let ids = sorted_ids(&graph);
        let act_reach = floyd_warshall(&actionable_downstream_adj(&graph, &ids));
        let ready_set: HashSet<&str> = ids
            .iter()
            .filter(|id| graph.is_ready(id))
            .map(String::as_str)
            .collect();

        for (i, id) in ids.iter().enumerate() {
            let node = &graph.nodes[id];
            let expected_ready = node.frontmatter.status.is_actionable()
                && node.frontmatter.needs.iter().all(|dep| {
                    graph
                        .nodes
                        .get(dep)
                        .is_some_and(|d| d.frontmatter.status.is_closed())
                });
            prop_assert_eq!(graph.is_ready(id), expected_ready);

            if ready_set.contains(id.as_str()) {
                for dep in &node.frontmatter.needs {
                    prop_assert!(!ready_set.contains(dep.as_str()));
                }
            }

            if node.frontmatter.status.is_actionable() && act_reach[i][i] {
                prop_assert!(!graph.is_ready(id));
            }
        }

        let target_id = node_id(target_idx % specs.len());
        let mut nodes_with_dangling = graph.nodes.clone();
        if let Some(target_node) = nodes_with_dangling.get_mut(&target_id) {
            target_node
                .frontmatter
                .needs
                .push("never-exists".to_string());
        }
        prop_assert!(!TaskGraph::new(nodes_with_dangling).is_ready(&target_id));
    }
}
