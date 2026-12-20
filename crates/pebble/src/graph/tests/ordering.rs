use super::*;

#[test]
fn test_default_order_respects_needs_and_priority() {
    let mut nodes = BTreeMap::new();

    let mut a = make_test_node("A", TaskStatus::todo(), vec![]);
    a.frontmatter.priority = Some(Priority::try_from(5).expect("Valid priority"));

    let mut b = make_test_node("B", TaskStatus::todo(), vec![]);
    b.frontmatter.priority = Some(Priority::try_from(1).expect("Valid priority"));

    let c = make_test_node("C", TaskStatus::todo(), vec!["A", "B"]);

    nodes.insert("A".to_string(), a);
    nodes.insert("B".to_string(), b);
    nodes.insert("C".to_string(), c);

    let graph = TaskGraph::new(nodes);
    let tasks: Vec<&TaskNode> = graph.nodes.values().collect();
    let ordered = graph
        .default_order(tasks)
        .expect("default_order should succeed");
    let ids: Vec<&str> = ordered
        .iter()
        .map(|node| node.frontmatter.id.as_str())
        .collect();

    assert_eq!(ids, vec!["B", "A", "C"]);
}

#[test]
fn test_default_order_prioritizes_newly_unlocked_task() {
    // A (P3) blocks B (P0), so A inherits effective P0 and runs ahead of C (P2).
    // Once A is emitted, newly unlocked B (P0) must jump ahead of C (P2).
    let mut nodes = BTreeMap::new();

    let mut a = make_test_node("A", TaskStatus::todo(), vec![]);
    a.frontmatter.priority = Priority::new(3);

    let mut b = make_test_node("B", TaskStatus::todo(), vec!["A"]);
    b.frontmatter.priority = Priority::new(0);

    let mut c = make_test_node("C", TaskStatus::todo(), vec![]);
    c.frontmatter.priority = Priority::new(2);

    nodes.insert("A".to_string(), a);
    nodes.insert("B".to_string(), b);
    nodes.insert("C".to_string(), c);

    let graph = TaskGraph::new(nodes);
    let tasks: Vec<&TaskNode> = graph.nodes.values().collect();
    let ordered = graph
        .default_order(tasks)
        .expect("default_order should succeed");
    let ids: Vec<&str> = ordered
        .iter()
        .map(|node| node.frontmatter.id.as_str())
        .collect();

    assert_eq!(ids, vec!["A", "B", "C"]);
}

#[test]
fn test_default_order_ranks_cycle_by_highest_priority_member() {
    // A P4 and a P0 task form a cycle whose minimum member key is
    // (eff P0, base P0). BLOCKER-P1 (P1) blocks DOWNSTREAM-P0 (P0), giving it
    // (eff P0, base P1). The cycle must sort ahead of BLOCKER-P1 whichever
    // member comes first inside the cycle, so try both namings.
    for (low_id, p0_id) in [("CYCLE-A", "CYCLE-B"), ("CYCLE-B", "CYCLE-A")] {
        let mut nodes = BTreeMap::new();

        let mut cycle_low = make_test_node(low_id, TaskStatus::todo(), vec![p0_id]);
        cycle_low.frontmatter.priority = Priority::new(4);

        let mut cycle_p0 = make_test_node(p0_id, TaskStatus::todo(), vec![low_id]);
        cycle_p0.frontmatter.priority = Priority::new(0);

        let mut blocker_p1 = make_test_node("BLOCKER-P1", TaskStatus::todo(), vec![]);
        blocker_p1.frontmatter.priority = Priority::new(1);

        let mut downstream_p0 =
            make_test_node("DOWNSTREAM-P0", TaskStatus::todo(), vec!["BLOCKER-P1"]);
        downstream_p0.frontmatter.priority = Priority::new(0);

        nodes.insert(low_id.to_string(), cycle_low);
        nodes.insert(p0_id.to_string(), cycle_p0);
        nodes.insert("BLOCKER-P1".to_string(), blocker_p1);
        nodes.insert("DOWNSTREAM-P0".to_string(), downstream_p0);

        let graph = TaskGraph::new(nodes);
        let tasks: Vec<&TaskNode> = graph.nodes.values().collect();
        let ordered = graph
            .default_order(tasks)
            .expect("default_order should succeed");
        let ids: Vec<&str> = ordered
            .iter()
            .map(|node| node.frontmatter.id.as_str())
            .collect();

        assert_eq!(
            ids,
            vec!["CYCLE-A", "CYCLE-B", "BLOCKER-P1", "DOWNSTREAM-P0"],
            "P0 member is {p0_id}"
        );
    }
}

#[test]
fn test_default_order_cycle_grouping_created_at() {
    let mut nodes = BTreeMap::new();

    let mut a = make_test_node("A", TaskStatus::todo(), vec!["B"]);
    let mut b = make_test_node("B", TaskStatus::todo(), vec!["A"]);
    let c = make_test_node("C", TaskStatus::todo(), vec!["A"]);

    a.frontmatter.created_at = Some(
        DateTime::parse_from_rfc3339("2026-01-02T00:00:00Z")
            .expect("Failed to parse datetime")
            .with_timezone(&Utc),
    );
    b.frontmatter.created_at = Some(
        DateTime::parse_from_rfc3339("2026-01-01T00:00:00Z")
            .expect("Failed to parse datetime")
            .with_timezone(&Utc),
    );

    nodes.insert("A".to_string(), a);
    nodes.insert("B".to_string(), b);
    nodes.insert("C".to_string(), c);

    let graph = TaskGraph::new(nodes);
    let tasks: Vec<&TaskNode> = graph.nodes.values().collect();
    let ordered = graph
        .default_order(tasks)
        .expect("default_order should succeed");
    let ids: Vec<&str> = ordered
        .iter()
        .map(|node| node.frontmatter.id.as_str())
        .collect();

    assert_eq!(ids, vec!["B", "A", "C"]);
}

#[test]
fn test_default_order_id_tiebreaker() {
    let mut nodes = BTreeMap::new();

    let a = make_test_node("A", TaskStatus::todo(), vec![]);
    let b = make_test_node("B", TaskStatus::todo(), vec![]);

    nodes.insert("B".to_string(), b);
    nodes.insert("A".to_string(), a);

    let graph = TaskGraph::new(nodes);
    let tasks: Vec<&TaskNode> = graph.nodes.values().collect();
    let ordered = graph
        .default_order(tasks)
        .expect("default_order should succeed");
    let ids: Vec<&str> = ordered
        .iter()
        .map(|node| node.frontmatter.id.as_str())
        .collect();

    assert_eq!(ids, vec!["A", "B"]);
}
