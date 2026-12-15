use std::cell::Cell;

use core_graphics::event::{CGEvent, EventField};

thread_local! {
    static TAG: Cell<Option<i64>> = const { Cell::new(None) };
}

struct RestoreTag(Option<i64>);

impl Drop for RestoreTag {
    fn drop(&mut self) {
        TAG.set(self.0);
    }
}

pub(crate) fn with<T>(tag: Option<i64>, emit: impl FnOnce() -> T) -> T {
    let _restore = RestoreTag(TAG.replace(tag));
    emit()
}

pub(crate) fn stamp(event: &CGEvent) {
    if let Some(tag) = TAG.get() {
        event.set_integer_value_field(EventField::EVENT_SOURCE_USER_DATA, tag);
    }
}

#[cfg(test)]
#[path = "event_tag_tests.rs"]
mod tests;
