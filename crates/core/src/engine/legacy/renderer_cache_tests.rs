use crate::adapter::minimal_accessibility_node as node;
use crate::engine::legacy::{
    fake_adapter::FakeAdapter, legacy_engine::LegacyEngine, legacy_home::LegacyHome,
};
use crate::{AdapterError, Deadline, Engine, RendererKind};
use std::time::SystemTime;

#[test]
fn chromium_is_activated_once_and_all_reads_ask_for_renderer_accessibility() {
    let _home = LegacyHome::new();
    let engine = LegacyEngine::new(FakeAdapter::new());
    engine.adapter.seams.lock().unwrap().effects.renderer.kind = Some(RendererKind::Chromium);
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("menubar".into(), node("menubar", "Menu bar"));
    let deadline = Deadline::standard().unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);

    engine.model(&app, None, &deadline).unwrap();
    engine.model(&app, None, &deadline).unwrap();

    {
        let seams = engine.adapter.seams.lock().unwrap();
        let renderer = &seams.effects.renderer;
        assert_eq!(renderer.probes, 1);
        assert_eq!(renderer.observation_flags, [true; 4]);
        assert_eq!(renderer.activations.len(), 1);
        assert_eq!(renderer.activations[0].pid.get(), app.pid as u32);
        assert_eq!(renderer.activations[0].instance, "fixture-instance");
    }

    let reopened = LegacyEngine::new(FakeAdapter::new());
    reopened.model(&app, None, &deadline).unwrap();
    let seams = reopened.adapter.seams.lock().unwrap();
    assert_eq!(seams.effects.renderer.probes, 0);
    assert_eq!(seams.effects.renderer.observation_flags, [true]);
    assert!(seams.effects.renderer.activations.is_empty());
}

#[test]
fn unknown_renderer_is_cached_without_forcing_and_rechecked_after_pid_reuse() {
    let _home = LegacyHome::new();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::standard().unwrap();
    let first = engine.apps(&deadline).unwrap().remove(0);
    engine.model(&first, None, &deadline).unwrap();

    let reopened = LegacyEngine::new(FakeAdapter::new());
    reopened.adapter.seams.lock().unwrap().effects.renderer.kind = Some(RendererKind::Chromium);
    reopened.model(&first, None, &deadline).unwrap();
    {
        let seams = reopened.adapter.seams.lock().unwrap();
        assert_eq!(seams.effects.renderer.probes, 0);
        assert_eq!(seams.effects.renderer.observation_flags, [false]);
        assert!(seams.effects.renderer.activations.is_empty());
    }

    *reopened.adapter.started_ms.lock().unwrap() = Some(first.started_ms + 1);
    let second = reopened.apps(&deadline).unwrap().remove(0);
    assert_eq!(second.pid, first.pid);
    reopened.model(&second, None, &deadline).unwrap();

    let seams = reopened.adapter.seams.lock().unwrap();
    assert_eq!(seams.effects.renderer.probes, 1);
    assert_eq!(seams.effects.renderer.observation_flags, [false, true]);
    assert_eq!(seams.effects.renderer.activations.len(), 1);
}

#[test]
fn renderer_probe_errors_leave_reads_usable_without_activation() {
    for error in [
        AdapterError::not_supported("renderer_kind"),
        AdapterError::timeout("renderer probe failed"),
    ] {
        let _home = LegacyHome::new();
        let engine = LegacyEngine::new(FakeAdapter::new());
        let deadline = Deadline::standard().unwrap();
        let app = engine.apps(&deadline).unwrap().remove(0);
        {
            let mut seams = engine.adapter.seams.lock().unwrap();
            seams.effects.renderer.kind = Some(RendererKind::Chromium);
            seams.effects.renderer.probe_error = Some(error);
        }
        let model = engine.model(&app, None, &deadline).unwrap();
        assert!(!model.windows[0].body.items.is_empty());
        {
            let seams = engine.adapter.seams.lock().unwrap();
            assert_eq!(seams.effects.renderer.observation_flags, [false]);
            assert!(seams.effects.renderer.activations.is_empty());
        }

        engine
            .adapter
            .seams
            .lock()
            .unwrap()
            .effects
            .renderer
            .probe_error = None;
        engine.model(&app, None, &deadline).unwrap();

        let seams = engine.adapter.seams.lock().unwrap();
        assert_eq!(seams.effects.renderer.probes, 2);
        assert_eq!(seams.effects.renderer.observation_flags, [false, true]);
        assert_eq!(seams.effects.renderer.activations.len(), 1);
    }
}

#[test]
fn failed_activation_waits_thirty_seconds_even_when_the_read_fails() {
    let _home = LegacyHome::new();
    let engine = LegacyEngine::new(FakeAdapter::new());
    {
        let mut seams = engine.adapter.seams.lock().unwrap();
        seams.effects.renderer.kind = Some(RendererKind::Chromium);
        seams.effects.renderer.activation_error = Some(AdapterError::timeout("Renderer busy"));
        seams
            .effects
            .reads
            .snapshot_errors
            .push_back(AdapterError::internal("Read failed"));
    }
    let deadline = Deadline::standard().unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);

    let before = SystemTime::now();
    assert!(engine.model(&app, None, &deadline).is_err());
    let after = SystemTime::now();
    let reopened = LegacyEngine::new(FakeAdapter::new());
    reopened.model(&app, None, &deadline).unwrap();
    assert!(
        reopened
            .adapter
            .seams
            .lock()
            .unwrap()
            .effects
            .renderer
            .activations
            .is_empty()
    );
    reopened
        .with_state(&app, deadline, |_, state, file| {
            let super::RendererCache::Checked {
                retry_activation_at,
                ..
            } = &mut state.renderer
            else {
                panic!("expected cached Chromium renderer");
            };
            let retry_at = retry_activation_at.unwrap();
            assert!(
                (before + super::ACTIVATION_COOLDOWN..=after + super::ACTIVATION_COOLDOWN)
                    .contains(&retry_at)
            );
            *retry_activation_at = Some(before);
            state.save(file)
        })
        .unwrap();
    reopened.model(&app, None, &deadline).unwrap();
    reopened.model(&app, None, &deadline).unwrap();
    let seams = reopened.adapter.seams.lock().unwrap();
    assert_eq!(seams.effects.renderer.activations.len(), 1);
}
