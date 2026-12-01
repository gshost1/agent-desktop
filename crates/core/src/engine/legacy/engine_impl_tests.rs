use super::*;
use crate::adapter::minimal_accessibility_node;
use crate::engine::legacy::{
    fake_adapter::{FakeAdapter, button, tree},
    locate,
    model_walk::ModelNode,
};
use crate::refs::refs_test_support::{HomeGuard, TempDir};
use crate::{
    AccessibilityNode, ActionResult, ActionStep, AdapterError, Change, DeliverySemantics,
    EngineLocator, PointerButton, RefusalCode, WindowKind,
};

fn fixture() -> (LegacyEngine<FakeAdapter>, AppId, Deadline) {
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::standard().unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    (engine, app, deadline)
}

fn ids(model: &AppModel) -> Vec<NodeId> {
    let mut ids = Vec::new();
    model_walk::visit(model, |_, _, node| ids.push(node.id()));
    ids
}

fn run_id(model: &AppModel) -> NodeId {
    locate::resolve(model, &locator(Some("Run"), None, None, None)).unwrap()
}

fn locator(
    name: Option<&str>,
    within: Option<NodeId>,
    nth: Option<u32>,
    after: Option<NodeId>,
) -> Target {
    Target::Locate {
        locator: EngineLocator::Match {
            name: name.map(str::to_owned),
            role: Some("button".into()),
            text: None,
            within,
            nth,
            after,
        },
    }
}

fn click() -> EngineAction {
    EngineAction::Click {
        count: 1,
        button: PointerButton::Left,
    }
}

#[test]
fn unchanged_reads_keep_ids_and_version_and_observe_returns_the_text_delta() {
    let _home = HomeGuard::new();
    let (engine, app, deadline) = fixture();
    let first = engine.model(&app, None, &deadline).unwrap();
    let second = engine.model(&app, None, &deadline).unwrap();
    assert_eq!(first, second);
    assert_eq!(first.windows[0].id, first.windows[0].body.id);
    assert_eq!(first.windows[1].kind, WindowKind::Sheet);
    assert!(first.windows[1].body.items.is_empty());

    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), tree("Done", "axtok1:run"));
    let observation = engine
        .observe(&app, None, Some(first.version), &deadline)
        .unwrap();
    assert_eq!(ids(&observation.model), ids(&first));
    assert_eq!(observation.model.version, first.version + 1);
    let expected = observation.changes.unwrap();
    let ChangesSince::Changes(changes) = &expected else {
        panic!("expected retained history")
    };
    assert_eq!(changes.to, observation.model.version);
    assert!(matches!(
        changes.records.as_slice(),
        [Change::Text { old, new, .. }] if old == "Ready" && new == "Done"
    ));
    assert_eq!(
        engine
            .changes_since(&app, first.version, &deadline)
            .unwrap(),
        expected
    );
}

#[test]
fn reading_another_window_preserves_the_first_body_and_refreshes_window_metadata() {
    let _home = HomeGuard::new();
    let (engine, app, deadline) = fixture();
    let first = engine.model(&app, None, &deadline).unwrap();
    engine.adapter.windows.lock().unwrap()[0].title = "Renamed".into();
    let second = engine
        .model(&app, Some(first.windows[1].id), &deadline)
        .unwrap();
    assert_eq!(second.windows[0].body, first.windows[0].body);
    assert_eq!(second.windows[0].title, "Renamed");
    assert!(!second.windows[1].body.items.is_empty());
    assert_eq!(
        engine.adapter.reads.lock().unwrap().as_slice(),
        ["w-1", "w-2"]
    );
    assert_eq!(
        engine
            .read(&app, Some(second.windows[1].id), &deadline)
            .unwrap(),
        "Other\nRun"
    );
}

#[test]
fn a_new_token_rebinds_actionable_refs_to_the_old_id() {
    let _home = HomeGuard::new();
    let (engine, app, deadline) = fixture();
    let first = engine.model(&app, None, &deadline).unwrap();
    let id = run_id(&first);
    let mut refreshed = tree("Ready", "axtok1:new-run");
    refreshed.children[0].children[0].identity.retained_object = Some("axtok1:run:text".into());
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), refreshed);
    let rebound = engine.model(&app, None, &deadline).unwrap();
    assert_eq!(run_id(&rebound), id);
    assert!(model_walk::control(&rebound, id).unwrap().rebound);
    engine
        .with_state(&app, deadline, |_, state, _| {
            assert_eq!(
                state.entry(id).unwrap().identity.retained_object.as_deref(),
                Some("axtok1:new-run")
            );
            Ok(())
        })
        .unwrap();
    assert_eq!(engine.model(&app, None, &deadline).unwrap(), rebound);
    assert_eq!(
        engine
            .act(&app, &Target::Id { id }, &click(), &deadline)
            .unwrap()
            .delivery,
        Delivery::Delivered
    );
}

#[test]
fn an_unknown_id_is_refused_before_dispatch() {
    let _home = HomeGuard::new();
    let (engine, app, deadline) = fixture();
    let error = engine
        .act(&app, &Target::Id { id: NodeId(1) }, &click(), &deadline)
        .unwrap_err();
    assert_eq!(error.code, RefusalCode::StaleRef);
    assert!(engine.adapter.actions.lock().unwrap().is_empty());
    assert!(engine.adapter.reads.lock().unwrap().is_empty());
}

#[test]
fn locators_apply_name_priority_scope_order_and_nth() {
    let _home = HomeGuard::new();
    let (engine, app, deadline) = fixture();
    let mut root = tree("Ready", "axtok1:run");
    root.children.push(another_panel());
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), root);
    let model = engine.model(&app, None, &deadline).unwrap();
    assert_eq!(
        locate::resolve(&model, &locator(Some("Missing"), None, None, None))
            .unwrap_err()
            .code,
        RefusalCode::ElementNotFound
    );
    assert_ne!(
        locate::resolve(&model, &locator(Some("run"), None, None, None)).unwrap(),
        locate::resolve(&model, &locator(Some("RUN"), None, Some(1), None)).unwrap()
    );
    assert_eq!(
        engine
            .act(
                &app,
                &locator(Some("RUN"), None, Some(1), None),
                &click(),
                &deadline
            )
            .unwrap()
            .delivery,
        Delivery::Delivered
    );
    let error = locate::resolve(&model, &locator(Some("Run"), None, None, None)).unwrap_err();
    assert_eq!(error.code, RefusalCode::AmbiguousTarget);
    assert_eq!(error.candidates.len(), 2);
    let first = error.candidates[0];
    let second = error.candidates[1];
    assert_eq!(
        locate::resolve(&model, &locator(Some("Run"), None, Some(2), None)).unwrap(),
        second
    );
    assert_eq!(
        locate::resolve(&model, &locator(Some("Run"), None, None, Some(first))).unwrap(),
        second
    );
    let mut scope = None;
    model_walk::visit(&model, |_, _, node| {
        if let ModelNode::Block(block) = node
            && block.label.as_deref() == Some("Secondary")
        {
            scope = Some(block.id);
        }
    });
    assert_eq!(
        locate::resolve(
            &model,
            &locator(Some("Run"), Some(scope.unwrap()), None, None)
        )
        .unwrap(),
        second
    );
}

fn another_panel() -> AccessibilityNode {
    let mut panel = minimal_accessibility_node("group", "Secondary");
    let mut exact = button("axtok1:lowercase");
    exact.identity.name = Some("run".into());
    panel.children = vec![button("axtok1:second"), exact];
    panel
}

#[test]
fn action_dispositions_survive_the_ref_action_pipeline() {
    let _home = HomeGuard::new();
    let (engine, app, deadline) = fixture();
    let before = engine.model(&app, None, &deadline).unwrap();
    let action = |response| {
        *engine.adapter.next_action.lock().unwrap() = Some(response);
        engine.act(
            &app,
            &Target::Id {
                id: run_id(&before),
            },
            &click(),
            &deadline,
        )
    };

    let delivered = || ActionResult::delivered_unverified("click");
    let verified = ActionResult::from_execution(
        &crate::Action::Click,
        vec![ActionStep::succeeded("observed_effect").with_verified(true)],
    );
    let result = action(Ok(verified)).unwrap();
    assert_eq!(
        result.delivery,
        Delivery::Verified {
            signal: "observed_effect".into()
        }
    );
    assert_eq!(
        (result.changes.from, result.changes.to),
        (before.version, before.version)
    );
    assert_eq!(
        action(Ok(delivered())).unwrap().delivery,
        Delivery::Delivered
    );
    assert_eq!(
        action(Ok(ActionResult::satisfied_without_delivery(
            "already_present"
        )))
        .unwrap()
        .delivery,
        Delivery::NotDelivered {
            signal: "already_present".into()
        },
    );
    let refused = AdapterError::internal("refused before send").unsent();
    assert_eq!(
        action(Err(refused)).unwrap_err().code,
        RefusalCode::Internal
    );
    let unknown = AdapterError::internal("failed after send")
        .with_disposition(DeliverySemantics::uncertain());
    assert_eq!(
        action(Err(unknown)).unwrap().delivery,
        Delivery::Uncertain {
            code: RefusalCode::Internal,
            message: "failed after send".into(),
        }
    );
    let unknown = AdapterError::internal("delivery unreported")
        .with_disposition(DeliverySemantics::unknown());
    assert!(matches!(
        action(Err(unknown)).unwrap().delivery,
        Delivery::Uncertain {
            code: RefusalCode::Internal,
            ..
        }
    ));
    assert_eq!(engine.adapter.actions.lock().unwrap().len(), 6);
}

#[test]
fn state_survives_a_new_engine_under_configured_home() {
    const CHILD: &str = "DESKREF_TEST_LEGACY_STATE_CHILD";
    if std::env::var_os(CHILD).is_some() {
        let (engine, app, deadline) = fixture();
        let first = engine.model(&app, None, &deadline).unwrap();
        drop(engine);
        let (second, same_app, deadline) = fixture();
        assert_eq!(app, same_app);
        assert_eq!(second.model(&same_app, None, &deadline).unwrap(), first);
        let state_file = std::path::PathBuf::from(std::env::var_os("AGENT_DESKTOP_HOME").unwrap())
            .join("engine/legacy/42-fixture-instance/state.json");
        assert!(state_file.is_file());
        std::fs::write(&state_file, b"invalid state").unwrap();
        assert_eq!(
            second.model(&same_app, None, &deadline).unwrap_err().code,
            RefusalCode::Internal
        );
        assert_eq!(std::fs::read(state_file).unwrap(), b"invalid state");
        return;
    }
    let home = TempDir::new();
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            concat!(
                module_path!(),
                "::state_survives_a_new_engine_under_configured_home"
            )
            .trim_start_matches("agent_desktop_core::"),
        ])
        .env(CHILD, "1")
        .env("AGENT_DESKTOP_HOME", home.path())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    assert!(
        home.path()
            .join("engine/legacy/42-fixture-instance/state.json")
            .is_file()
    );
}

#[test]
fn wait_returns_met_or_a_normal_timeout() {
    let _clock = crate::wait::deadline::VirtualClock::freeze();
    let _home = HomeGuard::new();
    let (engine, app, deadline) = fixture();
    let reached = engine
        .wait(
            &app,
            &WaitCondition::Text {
                text: "READY".into(),
            },
            &deadline,
        )
        .unwrap();
    assert!(reached.met);
    assert_eq!(reached.version, 1);
    let deadline = Deadline::after(225).unwrap();
    let timeout = engine
        .wait(
            &app,
            &WaitCondition::Text {
                text: "missing".into(),
            },
            &deadline,
        )
        .unwrap();
    assert!(!timeout.met);
    assert_eq!(timeout.version, reached.version);
    assert_eq!(timeout.elapsed_ms, 225);
}
