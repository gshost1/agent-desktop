use super::arena::TraversalArena;
use crate::tree::AXElement;
use agent_desktop_core::{
    DeferredRowScan, EvidenceRequirements, IdentifierEvidence, LocatorEvidence, LocatorField,
    LocatorRefEvidence, NameEvidence, ObservedSubtree,
};
use core_foundation::{array::CFArray, base::CFType};

pub(crate) struct ScanContext<'a> {
    pub(crate) scan: &'a DeferredRowScan,
    pub(crate) deadline: std::time::Instant,
    pub(crate) usage: &'a mut crate::tree::observation_usage::ObservationUsage,
    pub(crate) arena: &'a mut TraversalArena,
}

pub(crate) struct ScanRead {
    pub(crate) subtree: ObservedSubtree,
    pub(crate) text_fields: Vec<AXElement>,
    pub(crate) secure_fields: usize,
    pub(crate) label_parts: Vec<String>,
}

pub(crate) fn read_scan_subtree(
    element: &AXElement,
    parent_role: Option<&str>,
    context: &mut ScanContext<'_>,
) -> ScanRead {
    if !context.usage.claim_node() || !context.arena.enter(element) {
        return failed_read();
    }
    let read = read_scan_node(element, parent_role, context);
    context.arena.leave(element);
    read
}

fn failed_read() -> ScanRead {
    ScanRead {
        subtree: ObservedSubtree::new(unknown_evidence(), Vec::new(), false, None),
        text_fields: Vec::new(),
        secure_fields: 0,
        label_parts: Vec::new(),
    }
}

fn read_scan_node(
    element: &AXElement,
    parent_role: Option<&str>,
    context: &mut ScanContext<'_>,
) -> ScanRead {
    use crate::tree::properties::node_attribute_status as slots;
    let mut texts: [Option<String>; 23] = Default::default();
    let mut child_elements = Vec::new();
    let mut status = slots::NodeAttributeStatus::default();
    let mut hard_complete = true;
    let mut children_complete = true;
    let mut subrole_answered = false;
    let mask = crate::tree::properties::node_attribute_names::scan_attribute_mask();
    let (error, result) = crate::tree::properties::node_attribute_names::copy_node_attribute_values(
        element,
        mask,
        context.deadline,
    );
    if error != accessibility_sys::kAXErrorSuccess || result.is_null() {
        if !result.is_null() {
            drop(crate::tree::properties::cf_type::created_cf_array(result));
        }
        return failed_read();
    }
    let Some(values) = crate::tree::properties::cf_type::created_cf_array(result) else {
        return failed_read();
    };
    for (index, item) in crate::tree::properties::node_attribute_names::requested_indices(mask)
        .zip(values.into_iter())
    {
        if crate::tree::properties::node_attribute_decode::is_null(&item) {
            subrole_answered |= index == slots::SUBROLE;
            continue;
        }
        if let Some(error) = crate::tree::properties::node_attribute_decode::slot_error(&item) {
            status.record_slot_error(index, error);
            let answer = scan_slot_error_answer(index, error);
            subrole_answered |= answer.1;
            hard_complete &= answer.0;
            continue;
        }
        if index == slots::CHILDREN {
            read_scan_children(&item, &mut child_elements, &mut children_complete);
            continue;
        }
        if index == slots::TITLE_ELEMENT {
            texts[index] =
                super::deferred_scan_value::read_title_element_text(&item, context, &mut status);
            continue;
        }
        match crate::tree::properties::node_attribute_decode::text(index, &item, context.usage) {
            Some(value) if value.complete => {
                subrole_answered |= index == slots::SUBROLE;
                texts[index] = Some(value.value);
            }
            Some(_) => {
                status.record_truncated(index);
                hard_complete = false;
            }
            None if crate::tree::properties::node_attribute_decode::carries_no_text(
                index, &item,
            ) => {}
            None => {
                status.record_truncated(index);
                hard_complete = false;
            }
        }
    }
    let role = texts[slots::ROLE].clone();
    let subrole = texts[slots::SUBROLE].clone();
    hard_complete &= role.is_some() && subrole_answered;
    let canonical = role
        .as_deref()
        .map(|role| crate::tree::roles::ax_role_and_subrole_to_str(role, subrole.as_deref()));
    let secure = role.as_deref() == Some("AXSecureTextField")
        || subrole.as_deref() == Some("AXSecureTextField");
    let requirements = EvidenceRequirements {
        role: true,
        name: true,
        description: true,
        value: context.scan.needs_value(),
        ..EvidenceRequirements::default()
    };
    let wants_value = crate::tree::properties::node_attribute_names::should_read_value(
        requirements,
        role.as_deref(),
        subrole.as_deref(),
        role.is_some() && !status.role_unknown(),
        subrole_answered && !status.role_unknown(),
    ) && !secure;
    let mut value_complete = true;
    let value = wants_value
        .then(|| {
            super::deferred_scan_value::read_scan_value(
                element,
                context,
                &mut value_complete,
                &mut status,
            )
        })
        .flatten();
    hard_complete &= value_complete;
    let duplicate_column = canonical == Some("column")
        && parent_role.is_some_and(|role| matches!(role, "table" | "outline"));
    let mut children = Vec::new();
    if !duplicate_column {
        for child in child_elements {
            children.push(read_scan_subtree(&child, canonical, context));
        }
    }
    children_complete &= children.iter().all(|child| child.subtree.is_complete());
    hard_complete &= children_complete;
    let (evidence, text_fields, secure_fields, derived, label_parts) = scan_evidence(
        element,
        &texts,
        role.as_deref(),
        subrole.as_deref(),
        value.as_deref(),
        &children,
        context,
    );
    let name = crate::tree::query::evidence_fields::name_field(
        &evidence,
        &status,
        role.as_deref(),
        children_complete,
    );
    let description = crate::tree::query::evidence_fields::description_field(
        &evidence,
        &status,
        role.as_deref(),
        children_complete,
    );
    let role_field = crate::tree::query::evidence_fields::role_field(
        role.as_deref(),
        subrole.as_deref(),
        &status,
    );
    let states = if secure {
        LocatorField::Known(vec![agent_desktop_core::tree::state::SECURE.to_string()])
    } else {
        LocatorField::Known(Vec::new())
    };
    let descriptors = crate::tree::child_field_name::derived_descriptor(&name, derived);
    let evidence = LocatorEvidence {
        role: role_field,
        name,
        description,
        value: if wants_value {
            match value {
                Some(value) if value_complete => LocatorField::Known(value),
                _ if !value_complete => LocatorField::Unknown,
                _ => LocatorField::Absent,
            }
        } else {
            LocatorField::Unknown
        },
        identifiers: IdentifierEvidence::absent(),
        states,
        ref_evidence: LocatorRefEvidence {
            scrolls_vertically: None,
            window_bounds: LocatorField::Absent,
            bounds: LocatorField::Unknown,
            available_actions: LocatorField::Unknown,
            descriptors,
        },
    };
    ScanRead {
        subtree: ObservedSubtree::new(evidence, children_subtrees(children), hard_complete, None),
        text_fields,
        secure_fields,
        label_parts,
    }
}

fn children_subtrees(children: Vec<ScanRead>) -> Vec<ObservedSubtree> {
    children.into_iter().map(|child| child.subtree).collect()
}

fn unknown_evidence() -> LocatorEvidence {
    LocatorEvidence {
        role: LocatorField::Unknown,
        name: LocatorField::Unknown,
        description: LocatorField::Unknown,
        value: LocatorField::Unknown,
        identifiers: IdentifierEvidence::unknown(),
        states: LocatorField::Unknown,
        ref_evidence: LocatorRefEvidence {
            scrolls_vertically: None,
            window_bounds: LocatorField::Unknown,
            bounds: LocatorField::Unknown,
            available_actions: LocatorField::Unknown,
            descriptors: Default::default(),
        },
    }
}

fn scan_evidence(
    element: &AXElement,
    texts: &[Option<String>; 23],
    role: Option<&str>,
    subrole: Option<&str>,
    value: Option<&str>,
    children: &[ScanRead],
    context: &mut ScanContext<'_>,
) -> (
    NameEvidence,
    Vec<AXElement>,
    usize,
    Option<String>,
    Vec<String>,
) {
    use crate::tree::properties::node_attribute_status as slots;
    let (child_label, mut text_fields, mut secure_fields) = child_label_parts(children, context);
    if role == Some("AXTextField") {
        text_fields.push(element.clone());
    }
    if role == Some("AXSecureTextField") {
        secure_fields += 1;
    }
    let evidence = NameEvidence {
        explicit_label: texts[slots::LABEL].clone().or_else(|| {
            crate::tree::roles::accessible_name_from_subrole(subrole).map(str::to_owned)
        }),
        labelled_by_text: texts[slots::TITLE_ELEMENT].clone(),
        native_title: texts[slots::TITLE].clone(),
        static_value: (role == Some("AXStaticText"))
            .then(|| value.map(str::to_owned))
            .flatten(),
        child_label,
        placeholder: texts[slots::PLACEHOLDER].clone(),
        description: texts[slots::DESCRIPTION].clone(),
    };
    let derived = sole_text_field_name(
        role,
        &text_fields,
        secure_fields,
        child_label_none(&evidence),
        context,
    );
    let mut label_parts = Vec::new();
    if let Some(part) = crate::tree::child_labels::child_label_part(
        role,
        (role == Some("AXStaticText"))
            .then(|| value.map(str::to_owned))
            .flatten(),
        texts[slots::TITLE].clone(),
    ) {
        label_parts.push(part);
    }
    if matches!(role, Some("AXCell") | Some("AXGroup")) {
        for child in children.iter().filter(|child| {
            child.subtree.evidence().role.known().map(String::as_str) == Some("statictext")
        }) {
            label_parts.extend(child.label_parts.iter().cloned());
        }
    }
    (evidence, text_fields, secure_fields, derived, label_parts)
}

fn child_label_none(evidence: &NameEvidence) -> bool {
    evidence.child_label.is_none()
}

fn child_label_parts(
    children: &[ScanRead],
    context: &mut ScanContext<'_>,
) -> (Option<String>, Vec<AXElement>, usize) {
    let mut labels = Vec::new();
    let mut text_fields = Vec::new();
    let mut secure_fields = 0_usize;
    for child in children
        .iter()
        .take(crate::tree::child_labels::MAX_LABEL_ELEMENTS)
    {
        secure_fields += child.secure_fields;
        text_fields.extend(child.text_fields.iter().cloned());
        labels.extend(child.label_parts.iter().cloned());
    }
    let (label, _) = crate::tree::child_labels::join_unique_labels(labels, context.usage);
    (label, text_fields, secure_fields)
}

fn sole_text_field_name(
    role: Option<&str>,
    text_fields: &[AXElement],
    secure_fields: usize,
    no_label: bool,
    context: &mut ScanContext<'_>,
) -> Option<String> {
    let canonical = role.map(|role| crate::tree::roles::ax_role_and_subrole_to_str(role, None));
    if !matches!(canonical, Some("row" | "treeitem" | "cell")) || !no_label || secure_fields != 0 {
        return None;
    }
    let [field] = text_fields else {
        return None;
    };
    let mut complete = true;
    let mut status = crate::tree::properties::node_attribute_status::NodeAttributeStatus::default();
    let value =
        super::deferred_scan_value::read_scan_value(field, context, &mut complete, &mut status);
    crate::tree::child_field_name::field_name(None, true, value, complete)
}

fn scan_slot_error_answer(index: usize, error: i32) -> (bool, bool) {
    use crate::tree::properties::node_attribute_status::{ROLE, SUBROLE};
    let absent = crate::tree::properties::ax_absence::is_absent_attribute_error(error);
    (absent && index != ROLE, absent && index == SUBROLE)
}

fn read_scan_children(item: &CFType, elements: &mut Vec<AXElement>, complete: &mut bool) {
    use core_foundation::base::TCFType;
    use core_foundation_sys::array::CFArrayGetTypeID;
    use core_foundation_sys::base::CFGetTypeID;
    let reference = item.as_CFTypeRef();
    if unsafe { CFGetTypeID(reference) } != unsafe { CFArrayGetTypeID() } {
        *complete = false;
        return;
    }
    let array = unsafe { CFArray::<CFType>::wrap_under_get_rule(reference as _) };
    let expected = array.len();
    for value in array.iter() {
        if let Some(element) = crate::tree::properties::ax_value::retained_ax_element(&value) {
            elements.push(element);
        }
    }
    *complete &= elements.len() == expected as usize;
}

#[cfg(test)]
#[path = "deferred_scan_read_tests.rs"]
mod tests;
