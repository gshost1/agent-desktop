use agent_desktop_core::{AdapterError, ErrorCode, SURFACE_RESOLUTION_TIMEOUT_KIND};
use std::time::Instant;

pub(crate) fn elements(
    element: &super::AXElement,
    attribute: &str,
    deadline: Instant,
) -> Result<Vec<super::AXElement>, AdapterError> {
    elements_with_reader(attribute, deadline, |attribute| {
        super::query::child_read::read_attribute_children(
            element,
            attribute,
            agent_desktop_core::ObservationBudget::default().max_children_per_node,
            deadline,
        )
    })
}

fn elements_with_reader(
    attribute: &str,
    deadline: Instant,
    read_attribute: impl FnMut(&str) -> super::query::child_read::ChildRead,
) -> Result<Vec<super::AXElement>, AdapterError> {
    let read = super::query::child_source::read_resilient(&[attribute], deadline, read_attribute);
    if read.status.api_disabled {
        return Err(map_error(attribute, accessibility_sys::kAXErrorAPIDisabled));
    }
    ensure_before_deadline(deadline)?;
    if read.status.invalid_element {
        return Err(map_error(
            attribute,
            accessibility_sys::kAXErrorInvalidUIElement,
        ));
    }
    if !read.complete || read.truncated() {
        return Err(AdapterError::new(
            ErrorCode::AppUnresponsive,
            format!("Accessibility surface read was incomplete for {attribute}"),
        )
        .with_details(serde_json::json!({
            "kind": "surface_array_incomplete",
            "retryable": !read.complete
                && read.total_count <= agent_desktop_core::ObservationBudget::default().max_children_per_node
                && (read.status.count_changed || read.status.health.cannot_complete > 0),
            "attribute": attribute,
            "complete": false,
            "total_count": read.total_count,
            "loaded_count": read.elements.len(),
            "count_changed": read.status.count_changed,
            "ax_error": native_ax_error(
                read.status.api_disabled,
                read.status.invalid_element,
                read.status.health.cannot_complete,
            ),
            "read_health": read.status.health,
        })));
    }
    Ok(read.elements)
}

fn native_ax_error(api_disabled: bool, invalid_element: bool, cannot_complete: u64) -> Option<i32> {
    if api_disabled {
        Some(accessibility_sys::kAXErrorAPIDisabled)
    } else if invalid_element {
        Some(accessibility_sys::kAXErrorInvalidUIElement)
    } else if cannot_complete > 0 {
        Some(accessibility_sys::kAXErrorCannotComplete)
    } else {
        None
    }
}

pub(crate) fn element(
    source: &super::AXElement,
    attribute: &str,
    deadline: Instant,
) -> Result<Option<super::AXElement>, AdapterError> {
    prepare(source, deadline)?;
    recovered(attribute, deadline, || {
        super::properties::attributes::copy_element_attr_result(source, attribute, deadline)
    })
}

pub(crate) fn string(
    element: &super::AXElement,
    attribute: &str,
    deadline: Instant,
) -> Result<Option<String>, AdapterError> {
    prepare(element, deadline)?;
    recovered(attribute, deadline, || {
        super::properties::attributes::copy_string_attr_result(element, attribute, deadline)
    })
}

pub(crate) fn boolean(
    element: &super::AXElement,
    attribute: &str,
    deadline: Instant,
) -> Result<Option<bool>, AdapterError> {
    prepare(element, deadline)?;
    recovered(attribute, deadline, || {
        super::properties::attributes::copy_bool_attr_result(element, attribute, deadline)
    })
}

pub(crate) fn ensure_before_deadline(deadline: Instant) -> Result<(), AdapterError> {
    if Instant::now() >= deadline {
        return Err(deadline_error());
    }
    Ok(())
}

fn prepare(element: &super::AXElement, deadline: Instant) -> Result<(), AdapterError> {
    if deadline.saturating_duration_since(Instant::now()).is_zero() {
        return Err(deadline_error());
    }
    super::properties::attributes::set_messaging_timeout(element, deadline)?;
    Ok(())
}

/// A surface walk restarts from its root on a transient failure, so a read
/// that overran one IPC slice is retried in place first: one busy element
/// then costs another slice instead of another walk of the whole application.
fn recovered<T>(
    attribute: &str,
    deadline: Instant,
    read: impl FnMut() -> Result<Option<T>, i32>,
) -> Result<Option<T>, AdapterError> {
    finish(
        super::read_recovery::read(deadline, read),
        attribute,
        deadline,
    )
}

fn finish<T>(
    result: Result<Option<T>, i32>,
    attribute: &str,
    deadline: Instant,
) -> Result<Option<T>, AdapterError> {
    if result
        .as_ref()
        .is_err_and(|error| *error == accessibility_sys::kAXErrorAPIDisabled)
    {
        return Err(map_error(attribute, accessibility_sys::kAXErrorAPIDisabled));
    }
    ensure_before_deadline(deadline)?;
    result.map_err(|error| map_error(attribute, error))
}

pub(crate) fn map_error(attribute: &str, error: i32) -> AdapterError {
    use accessibility_sys::{
        kAXErrorAPIDisabled, kAXErrorCannotComplete, kAXErrorInvalidUIElement,
    };

    let code = if error == kAXErrorAPIDisabled {
        ErrorCode::PermDenied
    } else if error == kAXErrorCannotComplete {
        ErrorCode::Timeout
    } else if error == kAXErrorInvalidUIElement {
        ErrorCode::AppUnresponsive
    } else {
        ErrorCode::ActionFailed
    };
    AdapterError::new(
        code,
        format!("Accessibility surface read failed for {attribute}"),
    )
    .with_details(serde_json::json!({
        "attribute": attribute,
        "ax_error": error,
        "kind": "surface_read",
        "complete": false,
        "retryable": error == kAXErrorCannotComplete,
    }))
    .with_suggestion("Retry after the application finishes updating its accessibility surfaces")
}

/// Whether a surface read failed because the element it read no longer
/// exists. Only the caller knows whose element that was: the ref's own element
/// proves the ref stale, while a root or an element met mid-walk does not.
pub(crate) fn reports_invalid_element(error: &AdapterError) -> bool {
    error.details.as_ref().is_some_and(|details| {
        details["kind"] == "surface_read"
            && details["ax_error"].as_i64()
                == Some(i64::from(accessibility_sys::kAXErrorInvalidUIElement))
    })
}

fn deadline_error() -> AdapterError {
    AdapterError::timeout("Accessibility surface resolution exceeded its absolute deadline")
        .with_details(serde_json::json!({ "kind": SURFACE_RESOLUTION_TIMEOUT_KIND }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use accessibility_sys::{
        kAXErrorAPIDisabled, kAXErrorCannotComplete, kAXErrorInvalidUIElement,
    };

    #[test]
    fn classifier_preserves_permission_timeout_and_incomplete_observation() {
        assert_eq!(
            map_error("AXRole", kAXErrorAPIDisabled).code,
            ErrorCode::PermDenied
        );
        assert_eq!(
            map_error("AXRole", kAXErrorCannotComplete).code,
            ErrorCode::Timeout
        );
        assert_eq!(
            map_error("AXRole", kAXErrorInvalidUIElement).code,
            ErrorCode::AppUnresponsive
        );
        let stale = map_error("AXRole", kAXErrorInvalidUIElement);
        let details = stale.details.unwrap();
        assert_eq!(details["complete"], false);
        assert_eq!(details["retryable"], false);
        assert_eq!(details["ax_error"], kAXErrorInvalidUIElement);
    }

    #[test]
    fn only_an_invalid_element_read_reports_the_element_gone() {
        assert!(reports_invalid_element(&map_error(
            "AXRole",
            kAXErrorInvalidUIElement
        )));
        assert!(!reports_invalid_element(&map_error(
            "AXRole",
            kAXErrorCannotComplete
        )));
        assert!(!reports_invalid_element(&map_error(
            "AXRole",
            kAXErrorAPIDisabled
        )));
        let unrelated = AdapterError::new(ErrorCode::AppUnresponsive, "busy").with_details(
            serde_json::json!({ "kind": "resolution_ax_read", "ax_error": kAXErrorInvalidUIElement }),
        );
        assert!(!reports_invalid_element(&unrelated));
        assert!(!reports_invalid_element(&AdapterError::timeout("late")));
    }

    #[test]
    fn permission_failure_survives_expiry_but_success_never_does() {
        let expired = Instant::now();
        let permission = finish::<()>(Err(kAXErrorAPIDisabled), "AXRole", expired).unwrap_err();
        assert_eq!(permission.code, ErrorCode::PermDenied);
        let late_value = finish(Ok(Some(())), "AXRole", expired).unwrap_err();
        assert_eq!(late_value.code, ErrorCode::Timeout);
        assert_eq!(
            late_value.details.unwrap()["kind"],
            SURFACE_RESOLUTION_TIMEOUT_KIND
        );
        let permission = elements_with_reader("AXChildren", expired, |_| {
            let mut read = super::super::query::child_read::ChildRead::empty(false);
            read.status.api_disabled = true;
            read
        })
        .err()
        .expect("permission failure must reject the array read");
        assert_eq!(permission.code, ErrorCode::PermDenied);
        let late_array = elements_with_reader("AXChildren", expired, |_| {
            super::super::query::child_read::ChildRead::empty(true)
        })
        .err()
        .expect("expired deadline must reject the successful array read");
        assert_eq!(late_array.code, ErrorCode::Timeout);
        assert_eq!(
            late_array.details.unwrap()["kind"],
            SURFACE_RESOLUTION_TIMEOUT_KIND
        );
    }

    #[test]
    fn a_busy_read_is_retryable_while_a_terminal_one_is_not() {
        assert!(map_error("AXRole", kAXErrorCannotComplete).is_transient_incomplete_read());
        assert!(!map_error("AXRole", kAXErrorAPIDisabled).is_transient_incomplete_read());
        assert!(!map_error("AXRole", kAXErrorInvalidUIElement).is_transient_incomplete_read());
    }

    #[test]
    fn a_busy_attribute_is_read_again_before_the_walk_is_failed() {
        let mut calls = 0;
        let role = recovered(
            "AXRole",
            Instant::now() + std::time::Duration::from_secs(60),
            || {
                calls += 1;
                if calls == 1 {
                    Err(kAXErrorCannotComplete)
                } else {
                    Ok(Some("AXSheet".to_string()))
                }
            },
        );
        assert_eq!(role.unwrap().as_deref(), Some("AXSheet"));
        assert_eq!(calls, 2);
    }

    #[test]
    fn expired_deadline_fails_without_native_reads() {
        let error = ensure_before_deadline(Instant::now()).expect_err("expired deadline");

        assert_eq!(error.code, ErrorCode::Timeout);
    }

    #[test]
    fn native_ax_error_prioritizes_permission_over_other_signals() {
        assert_eq!(native_ax_error(true, true, 5), Some(kAXErrorAPIDisabled));
    }

    #[test]
    fn native_ax_error_reports_cannot_complete_when_reads_were_merely_busy() {
        assert_eq!(
            native_ax_error(false, false, 1),
            Some(kAXErrorCannotComplete)
        );
    }

    #[test]
    fn native_ax_error_is_absent_without_any_native_failure() {
        assert_eq!(native_ax_error(false, false, 0), None);
    }

    #[test]
    fn array_retryability_comes_from_native_transience_not_truncation() {
        for variant in 0..6 {
            let error = elements_with_reader(
                "AXChildren",
                Instant::now() + std::time::Duration::from_secs(1),
                |_| {
                    let mut read =
                        super::super::query::child_read::ChildRead::empty(matches!(variant, 2 | 5));
                    match variant {
                        0 => read.status.health.cannot_complete = 1,
                        1 => read.status.count_changed = true,
                        2 | 4 | 5 => {
                            read.total_count = agent_desktop_core::ObservationBudget::default()
                                .max_children_per_node
                                + 1;
                            if variant >= 4 {
                                read.status.health.cannot_complete = 1;
                                read.status.count_changed = true;
                            }
                        }
                        _ => read.status.health.native_read_failures = 1,
                    }
                    if variant == 5 {
                        read.complete = false;
                        read.prefix_certain = false;
                    }
                    read
                },
            )
            .err()
            .expect("incomplete array read must fail");
            assert_eq!(error.code, ErrorCode::AppUnresponsive);
            assert_eq!(error.is_transient_incomplete_read(), variant < 2);
            assert_eq!(error.permits_retry_by_default(), variant < 2);
        }
    }

    #[test]
    fn surface_read_recovers_transient_failure_before_reporting_missing_windows() {
        let mut calls = 0;
        let result = elements_with_reader(
            "AXWindows",
            Instant::now() + std::time::Duration::from_secs(60),
            |attribute| {
                assert_eq!(attribute, "AXWindows");
                calls += 1;
                let mut read = super::super::query::child_read::ChildRead::empty(calls > 1);
                read.status.health.cannot_complete = u64::from(calls == 1);
                read
            },
        );
        assert_eq!(calls, 2);
        assert!(result.unwrap().is_empty());
    }
}
