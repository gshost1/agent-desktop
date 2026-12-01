use super::AppLocks;
use crate::AppId;
use std::sync::Arc;

#[test]
fn only_operations_on_the_same_process_instance_share_a_lock() {
    let locks = AppLocks::default();
    let key = AppId {
        pid: 42,
        started_ms: 1,
        name: "First".into(),
        bundle_id: None,
    };
    let first = locks.for_app(&key).unwrap();
    let _held = first.lock().unwrap();
    let renamed = AppId {
        name: "Renamed".into(),
        ..key.clone()
    };
    let same = locks.for_app(&renamed).unwrap();
    assert!(Arc::ptr_eq(&first, &same));
    assert!(same.try_lock().is_err());
    let next = locks
        .for_app(&AppId {
            started_ms: 2,
            ..key.clone()
        })
        .unwrap();
    assert!(next.try_lock().is_ok());
    let other = locks.for_app(&AppId { pid: 43, ..key }).unwrap();
    assert!(other.try_lock().is_ok());
}
