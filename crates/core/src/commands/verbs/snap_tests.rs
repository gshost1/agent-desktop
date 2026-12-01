use crate::{Deadline, Item, MemorySessionState, NodeId, RefOwner, RoleWord, SessionState};

use super::super::{
    snap_options::SnapOptions, target_spec::TargetSpec, test_support::*, verb::Verb,
};

#[test]
fn snap_refuses_a_root_ref_whose_control_is_absent_or_hidden() {
    let app = app(1, "Editor");
    let Item::Control(mut hidden) = control(12, "Hidden", RoleWord::Button) else {
        panic!()
    };
    hidden.state.visible = false;
    for items in [vec![], vec![Item::Control(hidden)]] {
        let engine = replay(vec![observed(&app, None, items)]);
        let mut session = MemorySessionState::new();
        session.set_current_app(&app);
        let number = session.number(&RefOwner {
            app: app.clone(),
            id: NodeId(12),
        });
        let result = Verb::Snap(SnapOptions {
            root: Some(TargetSpec::Ref(number.to_string())),
            ..SnapOptions::default()
        })
        .execute(&mut context(
            &engine,
            &mut session,
            &Deadline::standard().unwrap(),
        ));
        assert_eq!(engine.remaining(), 0);
        let error = result.unwrap_err();
        assert_eq!(error.code, "stale_ref");
        assert_eq!(error.message, "Target is no longer available");
    }
}
