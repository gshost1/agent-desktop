use super::fake_adapter::FakeAdapter;
use crate::{AdapterError, NativeHandle, RefEntry};

pub(super) fn resolve(
    adapter: &FakeAdapter,
    entry: &RefEntry,
) -> Result<NativeHandle, AdapterError> {
    if let Some(error) = adapter.seams.lock().unwrap().strict_error.take() {
        return Err(error);
    }
    if entry
        .source
        .source_window_id
        .as_deref()
        .is_some_and(|window| {
            !adapter
                .windows
                .lock()
                .unwrap()
                .iter()
                .any(|live| live.id == window)
        })
    {
        return Err(AdapterError::stale_ref_because(
            "The window the ref was captured from is gone",
        ));
    }
    Ok(NativeHandle::new(entry.clone()))
}
