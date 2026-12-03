use super::focus_bridge_result::{ActivationResult, finish_activation};
use agent_desktop_core::AdapterError;

use crate::system::process::process_identity::ProcessIdentity;

struct ActivationContext {
    identity: ProcessIdentity,
    failure: Option<AdapterError>,
}

extern "C" fn verify_identity(context: *mut std::ffi::c_void) -> bool {
    let context = unsafe { &mut *context.cast::<ActivationContext>() };
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        match context.identity.still_matches() {
            Ok(true) => true,
            Ok(false) => {
                context.failure = Some(AdapterError::stale_ref_because(
                    "Target process instance changed before activation",
                ));
                false
            }
            Err(error) => {
                context.failure = Some(error);
                false
            }
        }
    }))
    .unwrap_or(false)
}

pub(crate) fn activate(identity: ProcessIdentity) -> Result<bool, AdapterError> {
    let mut context = ActivationContext {
        identity,
        failure: None,
    };
    let result = unsafe {
        agent_desktop_activate_application(
            identity.pid(),
            verify_identity,
            (&mut context as *mut ActivationContext).cast(),
        )
    };
    finish_activation(result, context.failure)
}

unsafe extern "C" {
    fn agent_desktop_activate_application(
        pid: i32,
        verify_identity: extern "C" fn(*mut std::ffi::c_void) -> bool,
        context: *mut std::ffi::c_void,
    ) -> ActivationResult;
}
