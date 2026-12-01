use super::*;
use crate::{adapter::MacOSAdapter, system::window::window_presence::WindowPresence};
use agent_desktop_core::ObservationOps;
use std::process::Command;

#[test]
fn adapter_cached_windows_excludes_the_previous_process_after_pid_reuse() {
    const ISOLATED: &str = "AGENT_DESKTOP_TEST_ISOLATED_CG_CACHE";
    if std::env::var_os(ISOLATED).is_none() {
        let test = concat!(
            module_path!(),
            "::adapter_cached_windows_excludes_the_previous_process_after_pid_reuse"
        )
        .trim_start_matches("agent_desktop_macos::");
        let output = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", test, "--nocapture"])
            .env(ISOLATED, "1")
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            output.status.success() && stdout.contains("1 passed"),
            "{stdout}\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
        return;
    }

    let worker = worker().unwrap();
    worker
        .capture(
            Instant::now() + CG_CALL_CAP,
            || {
                Ok(((), || {
                    Some(vec![WindowRecord {
                        app_name: "Fixture".into(),
                        pid: 42,
                        title: Some("Old document".into()),
                        window_number: 9,
                        bounds: Rect {
                            x: 0.0,
                            y: 0.0,
                            width: 100.0,
                            height: 100.0,
                        },
                        presence: WindowPresence::Onscreen,
                        process_instance: Some("macos-proc-v1:100:0".into()),
                    }])
                }))
            },
            CacheScope::All,
        )
        .unwrap();
    worker.wait_for_idle();

    let adapter = MacOSAdapter::new();
    let mut app = AppInfo {
        name: "Fixture".into(),
        pid: 42.into(),
        bundle_id: None,
        process_instance: Some("macos-proc-v1:100:0".into()),
        presentation: None,
    };
    let windows = adapter.cached_windows(&app).unwrap();
    assert_eq!(windows.len(), 1);
    assert_eq!(windows[0].id, "w-9");
    app.process_instance = Some("macos-proc-v1:101:0".into());
    assert!(adapter.cached_windows(&app).unwrap().is_empty());
}
