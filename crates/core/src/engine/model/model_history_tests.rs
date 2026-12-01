use crate::engine::model::ModelHistory;
use crate::engine::model::model_test_support::{app_model, control_item, text_item, window_model};
use crate::{ChangesSince, Item, NodeId, RoleWord};

#[test]
fn empty_and_evicted_versions_return_gone() {
    let mut history = ModelHistory::new();
    assert!(history.latest().is_none());
    assert_eq!(history.changes_since(1), ChangesSince::Gone);

    for version in 1..=9 {
        history.push(app_model(
            version,
            vec![window_model(
                1,
                "Main",
                vec![text_item(2, &format!("v{version}"))],
            )],
        ));
    }
    assert_eq!(history.latest().map(|m| m.version), Some(9));
    assert_eq!(history.changes_since(1), ChangesSince::Gone);
    let ChangesSince::Changes(set) = history.changes_since(2) else {
        panic!("version 2 should still be held");
    };
    assert_eq!(set.from, 2);
    assert_eq!(set.to, 9);
    assert!(!set.overflow);
    assert_eq!(set.records.len(), 1);
}

#[test]
fn overflow_clears_records_above_two_thousand() {
    let mut history = ModelHistory::new();
    let old_items: Vec<Item> = (10..2_020).map(|id| text_item(id, "a")).collect();
    let new_items: Vec<Item> = (10..2_020).map(|id| text_item(id, "b")).collect();
    history.push(app_model(1, vec![window_model(1, "Big", old_items)]));
    history.push(app_model(2, vec![window_model(1, "Big", new_items)]));

    let ChangesSince::Changes(set) = history.changes_since(1) else {
        panic!("expected changes");
    };
    assert!(set.overflow);
    assert!(set.records.is_empty());
}

#[test]
fn churn_reports_sorted_ids_touched_in_at_least_two_consecutive_diffs() {
    let mut history = ModelHistory::new();

    let mut ctrl = control_item(30, RoleWord::Textbox, "Field");
    let v1 = app_model(
        1,
        vec![window_model(
            1,
            "Main",
            vec![text_item(20, "00:01"), text_item(10, "0%"), ctrl.clone()],
        )],
    );

    if let Item::Control(ref mut c) = ctrl {
        c.value = Some("x".to_string());
        c.state.states = vec!["focused".to_string()];
    }
    let v2 = app_model(
        2,
        vec![window_model(
            1,
            "Main",
            vec![text_item(20, "00:02"), text_item(10, "50%"), ctrl.clone()],
        )],
    );

    let v3 = app_model(
        3,
        vec![window_model(
            1,
            "Main",
            vec![text_item(20, "00:03"), text_item(10, "100%"), ctrl],
        )],
    );

    history.push(v1);
    history.push(v2);
    history.push(v3);

    let ChangesSince::Changes(set) = history.changes_since(1) else {
        panic!("expected changes");
    };
    assert_eq!(set.churn, vec![NodeId(10), NodeId(20)]);
}

#[test]
fn history_round_trips_through_serde_json() {
    let mut history = ModelHistory::new();
    history.push(app_model(
        1,
        vec![window_model(1, "A", vec![text_item(2, "x")])],
    ));
    history.push(app_model(
        2,
        vec![window_model(1, "A", vec![text_item(2, "y")])],
    ));

    let json = serde_json::to_string(&history).expect("serialize");
    let restored: ModelHistory = serde_json::from_str(&json).expect("deserialize");
    assert_eq!(restored, history);
    assert_eq!(restored.changes_since(1), history.changes_since(1));
}

#[test]
fn push_replaces_existing_model_with_same_version() {
    let mut history = ModelHistory::new();
    history.push(app_model(
        1,
        vec![window_model(1, "A", vec![text_item(2, "first")])],
    ));
    history.push(app_model(
        1,
        vec![window_model(1, "A", vec![text_item(2, "replaced")])],
    ));
    let latest = history.latest().expect("latest");
    assert_eq!(latest.windows[0].body.items, vec![text_item(2, "replaced")]);
    let ChangesSince::Changes(set) = history.changes_since(1) else {
        panic!("expected changes");
    };
    assert!(set.records.is_empty());
    assert!(set.churn.is_empty());
}

#[test]
fn rebound_only_replaced_flips_are_excluded_from_churn() {
    let mut history = ModelHistory::new();
    let v1_btn = control_item(10, RoleWord::Button, "Save");
    let mut v2_btn = control_item(10, RoleWord::Button, "Save");
    if let Item::Control(ref mut c) = v2_btn {
        c.rebound = true;
    }
    let v3_btn = control_item(10, RoleWord::Button, "Save");

    history.push(app_model(1, vec![window_model(1, "Main", vec![v1_btn])]));
    history.push(app_model(2, vec![window_model(1, "Main", vec![v2_btn])]));
    history.push(app_model(3, vec![window_model(1, "Main", vec![v3_btn])]));

    let ChangesSince::Changes(set) = history.changes_since(1) else {
        panic!("expected changes");
    };
    assert!(set.churn.is_empty());
}
