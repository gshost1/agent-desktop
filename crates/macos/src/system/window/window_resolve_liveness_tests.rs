use super::*;
use crate::system::window::window_ax_state::WindowAxState;
use crate::system::window::window_presence::WindowPresence;
use std::cell::Cell;
use std::time::{Duration, Instant};

const NUMBER: i64 = 42;

struct FakeSources {
    record: WindowRecord,
    published: bool,
    complete: bool,
    on_any_space: Option<bool>,
    element: bool,
    cg_stalled: bool,
    ax_numbers: Vec<i64>,
    ax_pid: i32,
    instance_checks: Cell<usize>,
    instance_changed_after_list: bool,
    ax_lists: Cell<usize>,
    ax_reads: Cell<usize>,
    space_deadline: Cell<Option<Instant>>,
}

impl FakeSources {
    fn new(presence: WindowPresence) -> Self {
        Self {
            record: WindowRecord {
                app_name: "TextEdit".into(),
                pid: current_pid(),
                title: Some("Fixture".into()),
                window_number: NUMBER,
                bounds: agent_desktop_core::Rect {
                    x: 0.0,
                    y: 0.0,
                    width: 10.0,
                    height: 10.0,
                },
                presence,
                process_instance: Some(instance()),
            },
            published: false,
            complete: true,
            on_any_space: Some(false),
            element: false,
            cg_stalled: false,
            ax_numbers: Vec::new(),
            ax_pid: current_pid(),
            instance_checks: Cell::new(0),
            instance_changed_after_list: false,
            ax_lists: Cell::new(0),
            ax_reads: Cell::new(0),
            space_deadline: Cell::new(None),
        }
    }
}

impl WindowSources for FakeSources {
    fn record(&self, number: i64, _: Instant) -> Result<Option<WindowRecord>, AdapterError> {
        if self.cg_stalled {
            return Err(
                AdapterError::timeout("CG exact capture timed out").with_details(
                    serde_json::json!({ "kind": WINDOW_INVENTORY_TIMEOUT_KIND, "retryable": true }),
                ),
            );
        }
        Ok((number == NUMBER).then(|| self.record.clone()))
    }

    fn ax_state(&self, _: i32, _: Instant) -> Result<WindowAxState, AdapterError> {
        self.ax_reads.set(self.ax_reads.get() + 1);
        Ok(WindowAxState {
            focused: None,
            minimized_by_id: rustc_hash::FxHashMap::default(),
            accessible_window_ids: if self.published {
                rustc_hash::FxHashSet::from_iter([NUMBER])
            } else {
                rustc_hash::FxHashSet::default()
            },
            window_numbers_complete: self.complete,
            titles: Default::default(),
        })
    }

    fn is_on_any_space(&self, _: i64, deadline: Instant) -> Option<bool> {
        self.space_deadline.set(Some(deadline));
        self.on_any_space
    }

    fn element(
        &self,
        pid: i32,
        _: i64,
        _: Option<&str>,
        _: Instant,
    ) -> Result<Option<AXElement>, AdapterError> {
        Ok(self.element.then(|| crate::tree::element_for_pid(pid)))
    }

    fn numbered_ax_windows(
        &self,
        pid: i32,
        _: Instant,
    ) -> Result<Vec<(i64, AXElement)>, AdapterError> {
        self.ax_lists.set(self.ax_lists.get() + 1);
        Ok(self
            .ax_numbers
            .iter()
            .map(|number| (*number, crate::tree::element_for_pid(pid)))
            .collect())
    }

    fn element_pid(&self, _: &AXElement, _: Instant) -> Option<i32> {
        Some(self.ax_pid)
    }

    fn matches_instance(&self, pid: i32, instance: &str) -> Result<bool, AdapterError> {
        self.instance_checks.set(self.instance_checks.get() + 1);
        Ok(pid == current_pid()
            && self.record.process_instance.as_deref() == Some(instance)
            && !(self.instance_changed_after_list && self.ax_lists.get() > 0))
    }
}

fn current_pid() -> i32 {
    i32::try_from(std::process::id()).unwrap()
}

fn instance() -> String {
    crate::system::process::process_identity::token_for_pid(current_pid())
        .unwrap()
        .expect("current test process has an identity token")
}

fn requested() -> WindowInfo {
    WindowInfo {
        id: format!("w-{NUMBER}"),
        title: "Fixture".into(),
        app: "TextEdit".into(),
        pid: agent_desktop_core::ProcessId::try_from(current_pid()).unwrap(),
        process_instance: Some(instance()),
        bounds: None,
        state: agent_desktop_core::WindowState::default(),
    }
}

fn deadline() -> Instant {
    Instant::now() + Duration::from_secs(5)
}

fn element_error(sources: &FakeSources) -> AdapterError {
    match resolve_window_element_strict(&requested(), deadline(), sources, true) {
        Ok(_) => panic!("the element path resolved a window it should refuse"),
        Err(error) => error,
    }
}

fn stalled_sources(ax_numbers: Vec<i64>) -> FakeSources {
    let mut sources = FakeSources::new(WindowPresence::Offscreen);
    sources.cg_stalled = true;
    sources.ax_numbers = ax_numbers;
    sources
}

fn assert_retryable_cg_timeout(error: AdapterError) {
    assert_eq!(error.code, ErrorCode::Timeout);
    assert!(error.is_explicitly_retryable());
    assert_eq!(
        error.details.unwrap()["kind"],
        WINDOW_INVENTORY_TIMEOUT_KIND
    );
}

#[test]
fn exact_cg_stall_resolves_a_unique_ax_window_without_space_liveness() {
    let sources = stalled_sources(vec![NUMBER + 1, NUMBER]);
    assert!(resolve_window_element_strict(&requested(), deadline(), &sources, true).is_ok());
    assert_eq!(sources.ax_lists.get(), 1);
    assert_eq!(sources.instance_checks.get(), 2);
    assert_eq!(sources.ax_reads.get(), 0);
    assert_eq!(sources.space_deadline.get(), None);
}

#[test]
fn exact_cg_stall_without_read_fallback_returns_timeout_without_querying_ax() {
    let sources = stalled_sources(vec![NUMBER]);
    let Err(error) = resolve_window_element_strict(&requested(), deadline(), &sources, false)
    else {
        panic!("window resolution without read fallback should time out");
    };
    assert_retryable_cg_timeout(error);
    assert_eq!(sources.ax_lists.get(), 0);
}

#[test]
fn cg_answer_keeps_the_strict_path_when_it_cannot_verify_the_record() {
    let mut sources = FakeSources::new(WindowPresence::Offscreen);
    sources.record.pid += 1;
    sources.ax_numbers = vec![NUMBER];
    assert_eq!(element_error(&sources).code, ErrorCode::WindowNotFound);
    assert_eq!(sources.ax_lists.get(), 0);
}

#[test]
fn exact_cg_stall_with_no_matching_ax_window_returns_timeout() {
    assert_retryable_cg_timeout(element_error(&stalled_sources(vec![NUMBER + 1])));
}

#[test]
fn exact_cg_stall_with_duplicate_ax_window_numbers_returns_timeout() {
    assert_retryable_cg_timeout(element_error(&stalled_sources(vec![NUMBER, NUMBER])));
}

#[test]
fn exact_cg_stall_with_an_ax_pid_mismatch_returns_timeout() {
    let mut sources = stalled_sources(vec![NUMBER]);
    sources.ax_pid += 1;
    assert_retryable_cg_timeout(element_error(&sources));
}

#[test]
fn exact_cg_stall_with_a_reused_pid_returns_timeout() {
    let mut sources = stalled_sources(vec![NUMBER]);
    sources.record.process_instance = Some("another start time".into());
    assert_retryable_cg_timeout(element_error(&sources));
    assert_eq!(sources.ax_lists.get(), 0);
}

#[test]
fn exact_cg_stall_rejects_a_process_that_changed_during_the_ax_read() {
    let mut sources = stalled_sources(vec![NUMBER]);
    sources.instance_changed_after_list = true;
    assert_retryable_cg_timeout(element_error(&sources));
    assert_eq!(sources.instance_checks.get(), 2);
}

fn is_not_accessible(error: &AdapterError) -> bool {
    error.code == ErrorCode::ActionNotSupported
        && error.details.as_ref().map(|details| &details["kind"])
            == Some(&serde_json::json!("window_without_accessibility_element"))
}

#[test]
fn strict_resolve_reports_an_ordered_out_window_closed() {
    let sources = FakeSources::new(WindowPresence::Offscreen);
    let error = resolve_window_strict_with(&requested(), deadline(), &sources).unwrap_err();
    assert_eq!(error.code, ErrorCode::WindowNotFound);
}

#[test]
fn strict_resolve_keeps_a_window_on_another_space() {
    let mut sources = FakeSources::new(WindowPresence::Offscreen);
    sources.on_any_space = Some(true);
    let resolved = resolve_window_strict_with(&requested(), deadline(), &sources).unwrap();
    assert_eq!(resolved.id, format!("w-{NUMBER}"));
    assert_eq!(resolved.state.visible, Some(false));
}

#[test]
fn strict_resolve_keeps_an_offscreen_window_without_proof() {
    let mut unknown_space = FakeSources::new(WindowPresence::Offscreen);
    unknown_space.on_any_space = None;
    assert!(resolve_window_strict_with(&requested(), deadline(), &unknown_space).is_ok());
    let mut incomplete = FakeSources::new(WindowPresence::Offscreen);
    incomplete.complete = false;
    assert!(resolve_window_strict_with(&requested(), deadline(), &incomplete).is_ok());
}

#[test]
fn strict_resolve_keeps_a_hidden_application_window_it_still_publishes() {
    let mut sources = FakeSources::new(WindowPresence::Offscreen);
    sources.published = true;
    assert!(resolve_window_strict_with(&requested(), deadline(), &sources).is_ok());
}

#[test]
fn strict_resolve_reports_a_window_gone_from_core_graphics_closed() {
    let sources = FakeSources::new(WindowPresence::Offscreen);
    let mut gone = requested();
    gone.id = "w-43".into();
    let error = resolve_window_strict_with(&gone, deadline(), &sources).unwrap_err();
    assert_eq!(error.code, ErrorCode::WindowNotFound);
}

#[test]
fn element_path_keeps_not_accessible_for_a_window_on_another_space() {
    let mut sources = FakeSources::new(WindowPresence::Offscreen);
    sources.on_any_space = Some(true);
    let error = element_error(&sources);
    assert!(is_not_accessible(&error), "{error:?}");
}

#[test]
fn element_path_keeps_not_accessible_without_proof() {
    let mut sources = FakeSources::new(WindowPresence::Offscreen);
    sources.on_any_space = None;
    let error = element_error(&sources);
    assert!(is_not_accessible(&error), "{error:?}");
}

#[test]
fn element_path_reports_an_ordered_out_window_closed() {
    let sources = FakeSources::new(WindowPresence::Offscreen);
    let error = element_error(&sources);
    assert_eq!(error.code, ErrorCode::WindowNotFound);
}

#[test]
fn element_path_keeps_not_accessible_for_an_onscreen_window_without_reading_ax_state() {
    let sources = FakeSources::new(WindowPresence::Onscreen);
    let error = element_error(&sources);
    assert!(is_not_accessible(&error), "{error:?}");
    assert_eq!(sources.ax_reads.get(), 0);
}

#[test]
fn element_path_returns_a_published_element_without_reading_ax_state() {
    let mut sources = FakeSources::new(WindowPresence::Offscreen);
    sources.element = true;
    assert!(resolve_window_element_strict(&requested(), deadline(), &sources, true).is_ok());
    assert_eq!(sources.ax_reads.get(), 0);
}

#[test]
fn the_space_read_runs_within_the_command_deadline() {
    let sources = FakeSources::new(WindowPresence::Offscreen);
    let command_deadline = deadline();
    let _ = resolve_window_strict_with(&requested(), command_deadline, &sources);
    assert_eq!(sources.space_deadline.get(), Some(command_deadline));
}

#[test]
fn capture_resolve_reports_an_ordered_out_window_closed() {
    let sources = FakeSources::new(WindowPresence::Offscreen);
    let error = resolve_capture_window_with(&requested(), deadline(), &sources).unwrap_err();
    assert_eq!(error.code, ErrorCode::WindowNotFound);
}

#[test]
fn capture_resolve_keeps_a_window_on_another_space_or_without_proof() {
    for on_any_space in [Some(true), None] {
        let mut sources = FakeSources::new(WindowPresence::Offscreen);
        sources.on_any_space = on_any_space;
        let resolved = resolve_capture_window_with(&requested(), deadline(), &sources).unwrap();
        assert_eq!(resolved.state.visible, Some(false));
    }
}

#[test]
fn capture_resolve_reads_no_ax_state_for_an_onscreen_window() {
    let sources = FakeSources::new(WindowPresence::Onscreen);
    assert!(resolve_capture_window_with(&requested(), deadline(), &sources).is_ok());
    assert_eq!(sources.ax_reads.get(), 0);
}
