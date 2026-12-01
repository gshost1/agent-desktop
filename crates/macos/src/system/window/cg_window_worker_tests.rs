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
                Ok(((), || Some(vec![record(7)])))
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
        .capture::<(), fn() -> _>(
            started + Duration::from_secs(2),
            || panic!("a second capture was queued"),
            CacheScope::All,
        )
        .unwrap_err();
    assert!(started.elapsed() < CG_CALL_CAP / 2);
    assert_eq!(second.details.unwrap(), details);

    release.send(()).unwrap();
    worker.wait_for_idle();
    assert_eq!(worker.cached(42, "live"), vec![record(7)]);
    assert!(worker.cached(42, "new-process").is_empty());
    assert!(worker.state.timeout().details.unwrap()["last_good_age_ms"].is_number());
}

#[test]
fn an_exact_capture_does_not_refresh_the_age_of_other_records() {
    let worker = CgWorker::start().unwrap();
    worker
        .capture(
            Instant::now() + Duration::from_secs(1),
            || Ok(((), || Some(vec![record(1), record(2)]))),
            CacheScope::All,
        )
        .unwrap();
    worker.wait_for_idle();
    worker.state.expire_records();
    worker
        .capture(
            Instant::now() + Duration::from_secs(1),
            || Ok(((), || Some(vec![record(2)]))),
            CacheScope::Window(2),
        )
        .unwrap();
    worker.wait_for_idle();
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
                Ok(((), || None))
            },
            CacheScope::All,
        )
        .unwrap_err();
    let elapsed = started.elapsed();
    assert_eq!(error.code, ErrorCode::Timeout);
    assert!(elapsed >= remaining && elapsed < CG_CALL_CAP);
    release.send(()).unwrap();
}

#[test]
fn a_concurrent_caller_waits_for_a_fast_call() {
    let worker = CgWorker::start().unwrap();
    let (release, blocked) = mpsc::channel();
    let (started, entered) = mpsc::channel();
    let (calling, ready) = mpsc::channel();
    let (answer, result) = mpsc::channel();
    std::thread::scope(|scope| {
        scope.spawn(|| {
            worker
                .capture(
                    Instant::now() + CG_CALL_CAP,
                    move || {
                        started.send(()).unwrap();
                        blocked.recv().unwrap();
                        Ok(((), || None))
                    },
                    CacheScope::All,
                )
                .unwrap();
        });
        entered.recv_timeout(CG_CALL_CAP).unwrap();
        scope.spawn(|| {
            calling.send(()).unwrap();
            let outcome = worker.capture(
                Instant::now() + CG_CALL_CAP,
                || Ok((7, || None)),
                CacheScope::All,
            );
            answer.send(outcome).unwrap();
        });
        ready.recv_timeout(CG_CALL_CAP).unwrap();
        let early = result.recv_timeout(Duration::from_millis(20));
        release.send(()).unwrap();
        assert!(matches!(early, Err(mpsc::RecvTimeoutError::Timeout)));
        assert_eq!(result.recv_timeout(CG_CALL_CAP).unwrap().unwrap(), 7);
    });
}

#[test]
fn a_waiting_callers_deadline_does_not_interrupt_the_active_job() {
    let worker = CgWorker::start().unwrap();
    let (release, blocked) = mpsc::channel();
    let (started, entered) = mpsc::channel();
    std::thread::scope(|scope| {
        let first = scope.spawn(|| {
            worker.capture(
                Instant::now() + CG_CALL_CAP,
                move || {
                    started.send(()).unwrap();
                    blocked.recv().unwrap();
                    Ok((7, || None))
                },
                CacheScope::All,
            )
        });
        entered.recv_timeout(CG_CALL_CAP).unwrap();
        let started = Instant::now();
        let limit = Duration::from_millis(35);
        let result = worker.capture::<(), fn() -> _>(
            started + limit,
            || panic!("expired caller should never submit a job"),
            CacheScope::All,
        );
        let elapsed = started.elapsed();
        release.send(()).unwrap();
        assert!(is_stall(&result.unwrap_err()));
        assert!(elapsed >= limit && elapsed < CG_CALL_CAP);
        assert_eq!(first.join().unwrap().unwrap(), 7);
    });
}

#[test]
fn a_panicking_job_returns_internal_error_and_the_next_job_succeeds() {
    let worker = CgWorker::start().unwrap();
    let error = worker
        .capture::<(), fn() -> _>(
            Instant::now() + CG_CALL_CAP,
            || panic!("panicking CG job"),
            CacheScope::All,
        )
        .unwrap_err();
    assert_eq!(error.code, ErrorCode::Internal);
    assert_eq!(error.message, "CoreGraphics worker job panicked");
    assert_eq!(
        worker
            .capture(
                Instant::now() + CG_CALL_CAP,
                || Ok((7, || None)),
                CacheScope::All
            )
            .unwrap(),
        7
    );
}

#[test]
fn reply_is_sent_before_cache_work_finishes() {
    let worker = CgWorker::start().unwrap();
    let (release, blocked) = mpsc::channel();
    let outcome = worker.capture(
        Instant::now() + CG_CALL_CAP,
        move || {
            Ok((7, move || {
                blocked.recv().unwrap();
                Some(vec![record(7)])
            }))
        },
        CacheScope::All,
    );
    assert!(worker.cached(42, "live").is_empty());
    release.send(()).unwrap();
    assert_eq!(outcome.unwrap(), 7);
    worker.wait_for_idle();
    assert_eq!(worker.cached(42, "live"), vec![record(7)]);
}

#[test]
fn an_overdue_worker_is_replaced_with_at_most_one_orphan() {
    let worker = CgWorker::start().unwrap();
    let release_old = leave_blocked(&worker, 1);
    let release_new = leave_blocked(&worker, 2);

    let error = worker
        .capture::<(), fn() -> _>(
            Instant::now() + CG_CALL_CAP,
            || panic!("would be a third thread"),
            CacheScope::All,
        )
        .unwrap_err();
    assert!(is_stall(&error));
    assert_eq!(worker.state.lock_slot().unwrap().generation, 1);

    release_new.send(()).unwrap();
    worker.state.wait_until(|slot| slot.running_since.is_none());
    assert_eq!(worker.cached(42, "live"), vec![record(2)]);
    release_old.send(()).unwrap();
    worker.wait_for_idle();
    assert_eq!(worker.cached(42, "live"), vec![record(2)]);
}

fn leave_blocked(worker: &CgWorker, window: i64) -> mpsc::Sender<()> {
    let (release, blocked) = mpsc::channel();
    let (started, entered) = mpsc::channel();
    let error = worker
        .capture(
            Instant::now() + CG_CALL_CAP,
            move || {
                started.send(()).unwrap();
                blocked.recv().unwrap();
                Ok(((), move || Some(vec![record(window)])))
            },
            CacheScope::All,
        )
        .unwrap_err();
    assert!(is_stall(&error));
    entered.recv_timeout(Duration::from_secs(5)).unwrap();
    worker.state.lock_slot().unwrap().running_since = Some(Instant::now() - state::REPLACE_AFTER);
    release
}
