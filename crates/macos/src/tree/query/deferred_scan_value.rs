use super::deferred_scan_read::ScanContext;
use crate::tree::AXElement;
use core_foundation::base::CFType;

pub(super) fn read_title_element_text(
    item: &CFType,
    context: &mut ScanContext<'_>,
    status: &mut crate::tree::properties::node_attribute_status::NodeAttributeStatus,
) -> Option<String> {
    use crate::tree::properties::node_attribute_status::TITLE_ELEMENT;
    let Some(element) = crate::tree::properties::ax_value::retained_ax_element(item) else {
        status.record_truncated(TITLE_ELEMENT);
        return None;
    };
    let read = crate::tree::properties::attributes::copy_string_attr_bounded_result(
        &element,
        "AXTitle",
        context.deadline,
        context.usage,
    );
    match read {
        Ok(Some(value)) if value.complete => Some(value.value),
        Ok(_) => {
            status.record_truncated(TITLE_ELEMENT);
            None
        }
        Err(error) => {
            status.record_slot_error(TITLE_ELEMENT, error);
            None
        }
    }
}

pub(super) fn read_scan_value(
    element: &AXElement,
    context: &mut ScanContext<'_>,
    complete: &mut bool,
    status: &mut crate::tree::properties::node_attribute_status::NodeAttributeStatus,
) -> Option<String> {
    use crate::tree::properties::node_attribute_status::VALUE;
    let mask = crate::tree::properties::node_attribute_names::scan_value_mask();
    let (error, result) = crate::tree::properties::node_attribute_names::copy_node_attribute_values(
        element,
        mask,
        context.deadline,
    );
    if error != accessibility_sys::kAXErrorSuccess || result.is_null() {
        if !result.is_null() {
            drop(crate::tree::properties::cf_type::created_cf_array(result));
        }
        status.record_slot_error(VALUE, error);
        *complete &= crate::tree::properties::ax_absence::is_absent_attribute_error(error);
        return None;
    }
    let Some(values) = crate::tree::properties::cf_type::created_cf_array(result) else {
        status.record_truncated(VALUE);
        *complete = false;
        return None;
    };
    match values.into_iter().next() {
        Some(item) if crate::tree::properties::node_attribute_decode::is_null(&item) => None,
        Some(item) => {
            if let Some(error) = crate::tree::properties::node_attribute_decode::slot_error(&item) {
                status.record_slot_error(VALUE, error);
                *complete &= crate::tree::properties::ax_absence::is_absent_attribute_error(error);
                return None;
            }
            match crate::tree::properties::node_attribute_decode::text(VALUE, &item, context.usage)
            {
                Some(value) if value.complete => Some(value.value),
                _ => {
                    status.record_truncated(VALUE);
                    *complete = false;
                    None
                }
            }
        }
        None => {
            status.record_truncated(VALUE);
            *complete = false;
            None
        }
    }
}
