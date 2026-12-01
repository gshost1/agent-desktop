use super::*;

#[test]
fn a_typo_scores_above_an_unrelated_name() {
    assert!(similarity("Sav", "Save") > similarity("Sav", "Back"));
    assert!(similarity("Pirce", "Price ($)") > similarity("Pirce", "Quantity"));
    assert_eq!(similarity("", "Save"), 0.0);
}

#[test]
fn closest_uses_score_then_document_order_and_keeps_three_distinct_labels() {
    let labels = [
        (NodeId(9), "Back"),
        (NodeId(8), "Save"),
        (NodeId(7), "Save"),
        (NodeId(6), "Saved searches"),
        (NodeId(5), "Zebra"),
        (NodeId(4), "Saved pages"),
        (NodeId(3), "Saved links"),
    ];
    assert_eq!(
        closest("Sav", &labels),
        vec![NodeId(8), NodeId(4), NodeId(3)]
    );
}
