use super::*;
use crate::engine::legacy::legacy_home::LegacyHome;
use crate::engine::legacy::model_walk;
use crate::engine::legacy::{
    fake_adapter::{FakeAdapter, tree},
    locate,
};
use crate::refs::refs_test_support::TempDir;
use crate::{
    ActionResult, ActionStep, AdapterError, Change, DeliverySemantics, EngineLocator,
    PointerButton, RefusalCode, WindowKind,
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
    locate::resolve(
        model,
        &Default::default(),
        &Target::Locate {
            locator: EngineLocator::Match {
                name: Some("Run".into()),
                role: Some("button".into()),
                text: None,
                within: None,
                nth: None,
                after: None,
            },
        },
    )
    .unwrap()
}

fn click() -> EngineAction {
    EngineAction::Click {
        count: 1,
        button: PointerButton::Left,
    }
}

#[test]
fn unchanged_reads_keep_ids_and_version_and_observe_returns_the_text_delta() {
    let _home = LegacyHome::new();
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
    let _home = LegacyHome::new();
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
            .unwrap()
            .text,
        "Other\nRun"
    );
}

#[test]
fn a_new_token_rebinds_refs_and_descriptions_to_the_old_id() {
    let _home = LegacyHome::new();
    let (engine, app, deadline) = fixture();
    let first = engine.model(&app, None, &deadline).unwrap();
    let id = run_id(&first);
    let mut refreshed = tree("Ready", "axtok1:new-run");
    refreshed.children[0].children[0].identity.retained_object = Some("axtok1:run:text".into());
    refreshed.children[0].children[1].identity.description = Some("Run current report".into());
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
            assert_eq!(state.descriptions[&id].text, "Run current report");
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
    let _home = LegacyHome::new();
    let (engine, app, deadline) = fixture();
    let error = engine
        .act(&app, &Target::Id { id: NodeId(1) }, &click(), &deadline)
        .unwrap_err();
    assert_eq!(error.code, RefusalCode::StaleRef);
    assert!(engine.adapter.actions.lock().unwrap().is_empty());
    assert!(engine.adapter.reads.lock().unwrap().is_empty());
}

#[test]
fn action_dispositions_survive_the_ref_action_pipeline() {
    let _home = LegacyHome::new();
    let _clock = crate::wait::deadline::VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    let before = engine.model(&app, None, &deadline).unwrap();
    let action = |response| {
        let deadline = Deadline::standard().unwrap();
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
fn search_reads_on_screen_unfocused_windows_without_a_prior_model_read() {
    let _home = LegacyHome::new();
    let (engine, app, deadline) = fixture();
    let hits = engine.search(&app, "Other", None, &deadline).unwrap().hits;
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].text, "Other");
    assert_eq!(*engine.adapter.reads.lock().unwrap(), ["w-1", "w-2"]);
}

#[test]
fn adapter_refusal_kinds_reach_the_action_outcome() {
    let _home = LegacyHome::new();
    let (engine, app, deadline) = fixture();
    let model = engine.model(&app, None, &deadline).unwrap();
    let target = Target::Id { id: run_id(&model) };
    for (kind, code) in [
        ("menu_path_not_found", RefusalCode::MenuPathNotFound),
        ("target_disabled", RefusalCode::ElementDisabled),
    ] {
        let details = serde_json::json!({ "kind": kind });
        let error = AdapterError::internal("adapter refused the action")
            .with_details(details.clone())
            .unsent();
        *engine.adapter.next_action.lock().unwrap() = Some(Err(error));
        let error = engine.act(&app, &target, &click(), &deadline).unwrap_err();
        assert_eq!(error.code, code);
        let got = error.details.unwrap();
        assert_eq!(got["kind"], details["kind"]);
        if code == RefusalCode::ElementDisabled {
            assert!(got["node_id"].is_u64());
            assert_eq!(got["operation"], "click");
        } else {
            assert!(got.get("node_id").is_none());
        }
    }
}

#[test]
fn state_survives_a_new_engine_under_configured_home() {
    const CHILD: &str = "DESKREF_TEST_LEGACY_STATE_CHILD";
    if let Some(root) = std::env::var_os(CHILD) {
        let root = std::path::PathBuf::from(root);
        if std::env::var_os("DESKREF_HOME")
            .is_none_or(|value| !std::path::Path::new(&value).is_absolute())
        {
            crate::refs::set_home_override(root.parent().map(std::path::Path::to_path_buf));
        }
        let (engine, app, deadline) = fixture();
        let first = engine.model(&app, None, &deadline).unwrap();
        drop(engine);
        let state_file = root.join("engine/legacy/42-1700000000345/state.json");
        let (second, same_app, deadline) = fixture();
        assert_eq!(app, same_app);
        assert_eq!(second.model(&same_app, None, &deadline).unwrap(), first);
        std::fs::write(&state_file, b"invalid state").unwrap();
        let recovered = second.model(&same_app, None, &deadline).unwrap();
        assert_ne!(recovered.windows[0].id, first.windows[0].id);
        assert_eq!(second.model(&same_app, None, &deadline).unwrap(), recovered);
        return;
    }
    let _serial = LegacyHome::new();
    let home = TempDir::new();
    let old_home = TempDir::new();
    let mut command = std::process::Command::new(std::env::current_exe().unwrap());
    command
        .args([
            "--exact",
            concat!(
                module_path!(),
                "::state_survives_a_new_engine_under_configured_home"
            )
            .trim_start_matches("agent_desktop_core::"),
        ])
        .env("AGENT_DESKTOP_HOME", old_home.path());
    let default_root = home.path().join(".deskref");
    for (root, configured) in [
        (home.path(), Some(home.path().as_os_str())),
        (default_root.as_path(), None),
        (default_root.as_path(), Some(std::ffi::OsStr::new(""))),
        (
            default_root.as_path(),
            Some(std::ffi::OsStr::new("relative-deskref")),
        ),
    ] {
        command.env(CHILD, root).current_dir(home.path());
        match configured {
            Some(value) => command.env("DESKREF_HOME", value),
            None => command.env_remove("DESKREF_HOME"),
        };
        let output = command.output().unwrap();
        assert!(
            output.status.success(),
            "DESKREF_HOME={configured:?}: {}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(
            root.join("engine/legacy/42-1700000000345/state.json")
                .is_file()
        );
    }
    assert!(!home.path().join("relative-deskref").exists());
    assert!(!old_home.path().join("engine").exists());
}

#[test]
fn wait_returns_met_or_a_normal_timeout() {
    let _clock = crate::wait::deadline::VirtualClock::freeze();
    let _home = LegacyHome::new();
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
    assert!(timeout.elapsed_ms <= 169, "elapsed {}", timeout.elapsed_ms);
    assert!(
        deadline.remaining() >= std::time::Duration::from_millis(50),
        "remaining {:?}",
        deadline.remaining()
    );
}
