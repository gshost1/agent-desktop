use super::*;
use agent_desktop_core::ErrorCode;
use std::cell::Cell;

struct FakeAxWindows {
    windows: Vec<(Option<i64>, i32, bool)>,
    focused: Option<i64>,
    instance_checks_left: Cell<u32>,
    focus_deadline: Cell<Option<Instant>>,
    main_deadline: Cell<Option<Instant>>,
    slow_title_deadline: Option<Cell<Instant>>,
    kind_deadline: Cell<Option<Instant>>,
}

impl Default for FakeAxWindows {
    fn default() -> Self {
        Self {
            windows: vec![(Some(1), 7, false), (Some(2), 7, true)],
            focused: None,
            instance_checks_left: Cell::new(2),
            focus_deadline: Cell::new(None),
            main_deadline: Cell::new(None),
            slow_title_deadline: None,
            kind_deadline: Cell::new(None),
        }
    }
}

impl AxWindows for FakeAxWindows {
    type Element = usize;

    fn instance_is_current(&self, pid: i32, instance: &str) -> Result<bool, AdapterError> {
        assert_eq!(pid, 7);
        assert_eq!(instance, "current");
        let calls = self.instance_checks_left.get();
        self.instance_checks_left.set(calls.saturating_sub(1));
        Ok(calls > 0)
    }

    fn windows(&self, pid: i32, _: Instant) -> Result<Vec<Self::Element>, AdapterError> {
        assert_eq!(pid, 7);
        Ok((0..self.windows.len()).collect())
    }

    fn number(&self, window: &Self::Element, _: Instant) -> Result<Option<i64>, AdapterError> {
        self.windows[*window]
            .0
            .map(Some)
            .ok_or_else(|| AdapterError::timeout("window ID read failed"))
    }

    fn pid(&self, window: &Self::Element, _: Instant) -> Option<i32> {
        Some(self.windows[*window].1)
    }

    fn focused_number(&self, _: i32, deadline: Instant) -> Option<i64> {
        self.focus_deadline.set(Some(deadline));
        self.focused
    }

    fn is_main(&self, window: &Self::Element, deadline: Instant) -> bool {
        self.main_deadline.set(Some(deadline));
        self.windows[*window].2
    }

    fn surface_kind(&self, window: &Self::Element, deadline: Instant) -> Option<&'static str> {
        self.kind_deadline.set(Some(deadline));
        if self.slow_title_deadline.is_some() {
            return None;
        }
        known_window_kind(Some("AXWindow"), (*window == 0).then_some("AXDialog"))
    }

    fn title_and_minimized(
        &self,
        _: &Self::Element,
        deadline: Instant,
    ) -> (Option<String>, Option<bool>) {
        if let Some(title_deadline) = &self.slow_title_deadline {
            title_deadline.set(deadline);
            std::thread::sleep(deadline.saturating_duration_since(Instant::now()));
            return (Some("Fixture title".into()), None);
        }
        (None, None)
    }
}

fn app() -> AppInfo {
    AppInfo {
        name: "Fixture".into(),
        pid: 7.into(),
        bundle_id: None,
        process_instance: Some("current".into()),
        presentation: None,
    }
}

#[test]
fn native_cg_and_ax_window_kind_mappings_agree() {
    use crate::tree::surface_inventory::engine_window_kind;

    for (role, subrole, expected) in [
        ("AXWindow", Some("AXDialog"), "alert"),
        ("AXWindow", Some("AXAlert"), "alert"),
        ("AXWindow", Some("AXSystemDialog"), "dialog"),
        ("AXDialog", None, "dialog"),
        ("AXAlert", None, "alert"),
        ("AXWindow", Some("AXSheet"), "sheet"),
        ("AXSheet", None, "sheet"),
        ("AXWindow", Some("AXPopover"), "popover"),
    ] {
        assert_eq!(engine_window_kind(Some(role), subrole), Some(expected));
        assert_eq!(known_window_kind(Some(role), subrole), Some(expected));
    }
    let role = Some("AXWindow");
    let subrole = Some("AXStandardWindow");
    assert_eq!(engine_window_kind(role, subrole), None);
    assert_eq!(known_window_kind(role, subrole), Some("window"));
}

#[test]
fn a_failed_kind_read_gets_a_fresh_attempt_after_a_slow_title_read() {
    let source = FakeAxWindows {
        windows: vec![(Some(1), 7, true)],
        slow_title_deadline: Some(Cell::new(Instant::now())),
        ..FakeAxWindows::default()
    };
    let deadline = Instant::now() + Duration::from_secs(5);
    let windows = list_with(&source, &app(), deadline).unwrap();
    let title_deadline = source.slow_title_deadline.unwrap().get();
    let kind_deadline = source.kind_deadline.get().unwrap();

    assert!(kind_deadline > title_deadline);
    assert!(kind_deadline <= deadline);
    assert_eq!(windows[0].info.title, "Fixture title");
    assert_eq!(windows[0].surface_kind, None);
}

#[test]
fn list_prefers_the_main_window_when_focus_is_unknown() {
    let source = FakeAxWindows::default();
    let budget = Duration::from_millis(800);
    let before = Instant::now();
    let windows = list_with(&source, &app(), before + budget).unwrap();
    assert_eq!(windows[0].info.id, "w-1");
    assert_eq!(windows[0].surface_kind.as_deref(), Some("alert"));
    assert!(!windows[0].info.state.is_focused);
    assert_eq!(windows[1].info.id, "w-2");
    assert!(windows[1].info.state.is_focused);
    assert_eq!(windows[1].info.process_instance.as_deref(), Some("current"));
    assert!(source.focus_deadline.get().unwrap() > before + Duration::from_millis(50));
    assert!(source.main_deadline.get().unwrap() <= Instant::now() + budget / 4);
}

#[test]
fn list_prefers_a_verified_focus_over_the_main_window() {
    let source = FakeAxWindows {
        focused: Some(1),
        ..FakeAxWindows::default()
    };
    let windows = list_with(&source, &app(), Instant::now() + Duration::from_secs(5)).unwrap();
    assert!(windows[0].info.state.is_focused);
    assert!(!windows[1].info.state.is_focused);
    assert!(source.main_deadline.get().is_none());
}

#[test]
fn list_skips_a_window_whose_number_read_failed() {
    let mut source = FakeAxWindows::default();
    source.windows[0].0 = None;
    let windows = list_with(&source, &app(), Instant::now() + Duration::from_secs(5)).unwrap();
    assert_eq!(windows.len(), 1);
    assert_eq!(windows[0].info.id, "w-2");
    assert!(windows[0].info.state.is_focused);
}

#[test]
fn list_refuses_duplicates_mismatched_pids_and_process_reuse() {
    for source in [
        FakeAxWindows {
            windows: vec![(Some(1), 7, false), (Some(1), 7, true)],
            ..FakeAxWindows::default()
        },
        FakeAxWindows {
            windows: vec![(Some(1), 8, true)],
            ..FakeAxWindows::default()
        },
        FakeAxWindows {
            instance_checks_left: Cell::new(0),
            ..FakeAxWindows::default()
        },
        FakeAxWindows {
            instance_checks_left: Cell::new(1),
            ..FakeAxWindows::default()
        },
    ] {
        let error =
            list_with(&source, &app(), Instant::now() + Duration::from_secs(5)).unwrap_err();
        assert_eq!(error.code, ErrorCode::Timeout);
        assert_eq!(error.details.unwrap()["retryable"], true);
    }
}
