use super::*;

#[test]
fn test_blocking_is_sorted_and_deduplicated() {
    let mut nodes = BTreeMap::new();
    nodes.insert(
        "ROOT".to_string(),
        make_test_node("ROOT", TaskStatus::todo(), vec![]),
    );
    nodes.insert(
        "C".to_string(),
        make_test_node("C", TaskStatus::todo(), vec!["ROOT"]),
    );
    nodes.insert(
        "A".to_string(),
        make_test_node("A", TaskStatus::in_progress(), vec!["ROOT"]),
    );
    nodes.insert(
        "B".to_string(),
        make_test_node("B", TaskStatus::todo(), vec!["ROOT", "ROOT"]),
    );
    nodes.insert(
        "D".to_string(),
        make_test_node("D", TaskStatus::done(), vec!["ROOT"]),
    );

    let graph = TaskGraph::new(nodes);
    assert_eq!(graph.blocking("ROOT"), vec!["A", "B", "C"]);
    assert!(graph.blocking("UNKNOWN").is_empty());
}

#[test]
fn test_blocked_by_deduplicates_preserving_needs_order() {
    let mut nodes = BTreeMap::new();
    nodes.insert(
        "Z".to_string(),
        make_test_node("Z", TaskStatus::todo(), vec![]),
    );
    nodes.insert(
        "DONE".to_string(),
        make_test_node("DONE", TaskStatus::done(), vec![]),
    );
    nodes.insert(
        "A".to_string(),
        make_test_node("A", TaskStatus::in_progress(), vec![]),
    );
    nodes.insert(
        "TARGET".to_string(),
        make_test_node(
            "TARGET",
            TaskStatus::todo(),
            vec!["Z", "DONE", "A", "Z", "MISSING", "MISSING"],
        ),
    );

    let graph = TaskGraph::new(nodes);
    assert_eq!(graph.blocked_by("TARGET"), vec!["Z", "A", "MISSING"]);
    assert!(graph.blocked_by("UNKNOWN").is_empty());
}
