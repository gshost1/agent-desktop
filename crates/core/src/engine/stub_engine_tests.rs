use super::StubEngine;
use crate::{AppId, Deadline, Engine, RefusalCode};

#[test]
fn every_stub_call_is_platform_not_supported() {
    let engine = StubEngine;
    let deadline = Deadline::after(1_000).unwrap();
    let app = AppId {
        pid: 1,
        bundle_id: None,
        name: "Fixture".into(),
        started_ms: 0,
    };
    assert_eq!(
        engine.apps(&deadline).unwrap_err().code,
        RefusalCode::PlatformNotSupported
    );
    assert_eq!(
        engine.model(&app, None, &deadline).unwrap_err().code,
        RefusalCode::PlatformNotSupported
    );
}
