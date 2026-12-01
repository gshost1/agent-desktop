use super::*;
use crate::system::window::window_presence::WindowPresence;
use agent_desktop_core::{ErrorCode, Rect};

fn record(window_number: i64) -> WindowRecord {
    WindowRecord {
        app_name: "Fixture".into(),
        pid: 42,
        title: Some("Document".into()),
        window_number,
        bounds: Rect {
            x: 0.0,
            y: 0.0,
            width: 100.0,
            height: 100.0,
        },
        presence: WindowPresence::Onscreen,
        process_instance: Some("live".into()),
    }
}

#[test]
fn a_stalled_call_times_out_and_rejects_other_jobs_but_updates_cache_when_it_returns() {
    let worker = CgWorker::start().unwrap();
    let (release, blocked) = mpsc::channel();
    let started = Instant::now();
    let deadline = started + Duration::from_secs(3);
    let first = worker
        .capture(
            deadline,
            move || {
                let _ = blocked.recv();
                Ok(((), Some(vec![record(7)])))
            },
            CacheScope::All,
        )
        .unwrap_err();

    assert_eq!(first.code, ErrorCode::Timeout);
    assert!(is_stall(&first));
    assert!(first.is_explicitly_retryable());
    assert!(started.elapsed() >= CG_CALL_CAP);
    assert!(Instant::now() < deadline);
    let details = first.details.unwrap();
    assert_eq!(details["kind"], WINDOW_INVENTORY_TIMEOUT_KIND);
    assert!(details["last_good_age_ms"].is_null());

    let started = Instant::now();
    let second = worker
        .capture::<()>(
            started + Duration::from_secs(2),
            || panic!("a second capture was queued"),
            CacheScope::All,
        )
        .unwrap_err();
    assert!(started.elapsed() < CG_CALL_CAP / 2);
    assert_eq!(second.details.unwrap(), details);

    release.send(()).unwrap();
    let wait_limit = Instant::now() + Duration::from_secs(1);
    while worker.state.busy.load(Ordering::Acquire) && Instant::now() < wait_limit {
        std::thread::yield_now();
    }
    assert!(!worker.state.busy.load(Ordering::Acquire));
    assert_eq!(worker.cached(42, "live"), vec![record(7)]);
    assert!(worker.cached(42, "new-process").is_empty());
    assert!(worker.timeout().details.unwrap()["last_good_age_ms"].is_number());
}

#[test]
fn an_exact_capture_does_not_refresh_the_age_of_other_records() {
    let worker = CgWorker::start().unwrap();
    worker
        .capture(
            Instant::now() + Duration::from_secs(1),
            || Ok(((), Some(vec![record(1), record(2)]))),
            CacheScope::All,
        )
        .unwrap();
    for (captured, _) in worker.state.records.lock().unwrap().values_mut() {
        *captured -= MAX_CACHE_AGE;
    }
    worker
        .capture(
            Instant::now() + Duration::from_secs(1),
            || Ok(((), Some(vec![record(2)]))),
            CacheScope::Window(2),
        )
        .unwrap();
    assert_eq!(worker.cached(42, "live"), vec![record(2)]);
}

#[test]
fn a_shorter_caller_deadline_wins_over_the_worker_cap() {
    let worker = CgWorker::start().unwrap();
    let (release, blocked) = mpsc::channel();
    let remaining = Duration::from_millis(35);
    let started = Instant::now();
    let error = worker
        .capture(
            started + remaining,
            move || {
                let _ = blocked.recv();
                Ok(((), None))
            },
            CacheScope::All,
        )
        .unwrap_err();
    let elapsed = started.elapsed();
    assert_eq!(error.code, ErrorCode::Timeout);
    assert!(elapsed >= remaining && elapsed < CG_CALL_CAP);
    release.send(()).unwrap();
}
