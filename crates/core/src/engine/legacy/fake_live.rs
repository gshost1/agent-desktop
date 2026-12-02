use super::fake_adapter::FakeAdapter;
use crate::{
    AdapterError, ElementState, IdentifierEvidence, LiveElement, LiveIdentity, LocatorField,
    NativeHandle, RefEntry,
};

pub(super) fn read(
    adapter: &FakeAdapter,
    handle: &NativeHandle,
) -> Result<LiveElement, AdapterError> {
    if !adapter.actions.lock().unwrap().is_empty()
        && let Some(error) = adapter
            .seams
            .lock()
            .unwrap()
            .effects
            .post_dispatch_live_error
            .take()
    {
        return Err(error);
    }
    let entry = handle.downcast_ref::<RefEntry>().unwrap();
    let mut identifiers = IdentifierEvidence::absent();
    if let Some(token) = &entry.identity.retained_object {
        identifiers = identifiers.with_retained_object(token.clone());
    }
    Ok(LiveElement {
        identity: LiveIdentity {
            name: field(entry.identity.name.clone()),
            description: field(entry.identity.description.clone()),
            identifiers,
        },
        state: ElementState {
            role: entry.identity.role.clone(),
            states: entry.capabilities.states.clone(),
            value: entry.identity.value.clone(),
            enabled: Some(true),
            hidden: Some(false),
            offscreen: Some(false),
        },
        states_complete: true,
        bounds: entry.geometry.bounds,
        available_actions: entry.capabilities.available_actions.clone(),
    })
}

fn field(value: Option<String>) -> LocatorField<String> {
    value.map_or(LocatorField::Absent, LocatorField::Known)
}
