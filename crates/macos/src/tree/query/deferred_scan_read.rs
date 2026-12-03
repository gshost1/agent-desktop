use crate::tree::AXElement;
use agent_desktop_core::{
    DeferredRowScan, LocatorField, NameEvidence, scan_child_label_result, scan_value_permitted,
};
use core_foundation::{array::CFArray, base::CFType};

pub(super) struct ScanNode {
    pub(super) role: Option<String>,
    pub(super) subrole: Option<String>,
    pub(super) evidence: NameEvidence,
    pub(super) name: Option<String>,
    pub(super) value: Option<String>,
    pub(super) children: Vec<ScanNode>,
    pub(super) complete: bool,
}

pub(super) fn scan_node(
    element: &AXElement,
    scan: &DeferredRowScan,
    deadline: std::time::Instant,
    usage: &mut crate::tree::observation_usage::ObservationUsage,
    parent_role: Option<&str>,
) -> ScanNode {
    let mut ancestors = Vec::new();
    scan_node_guarded(element, scan, deadline, usage, parent_role, &mut ancestors)
}

fn scan_node_guarded(
    element: &AXElement,
    scan: &DeferredRowScan,
    deadline: std::time::Instant,
    usage: &mut crate::tree::observation_usage::ObservationUsage,
    parent_role: Option<&str>,
    ancestors: &mut Vec<AXElement>,
) -> ScanNode {
    if !usage.claim_node() || scan_cycle_detected(ancestors, element) {
        return ScanNode::failed();
    }
    ancestors.push(element.clone());
    let mut texts: [Option<String>; 23] = Default::default();
    let mut child_elements = Vec::new();
    let mut complete = true;
    let mut status = crate::tree::properties::node_attribute_status::NodeAttributeStatus::default();
    let mut children_complete = true;
    let mut subrole_answered = false;
    let mask = crate::tree::properties::node_attribute_names::scan_attribute_mask();
    let (error, result) = crate::tree::properties::node_attribute_names::copy_node_attribute_values(
        element, mask, deadline,
    );
    if error != accessibility_sys::kAXErrorSuccess || result.is_null() {
        if !result.is_null() {
            drop(crate::tree::properties::cf_type::created_cf_array(result));
        }
        return ScanNode::failed();
    }
    let Some(values) = crate::tree::properties::cf_type::created_cf_array(result) else {
        return ScanNode::failed();
    };
    for (index, item) in crate::tree::properties::node_attribute_names::requested_indices(mask)
        .zip(values.into_iter())
    {
        if crate::tree::properties::node_attribute_decode::is_null(&item) {
            subrole_answered |= index == crate::tree::properties::node_attribute_status::SUBROLE;
            continue;
        }
        if let Some(error) = crate::tree::properties::node_attribute_decode::slot_error(&item) {
            status.record_slot_error(index, error);
            let answer = scan_slot_error_answer(index, error);
            subrole_answered |= answer.1;
            complete &= answer.0;
            continue;
        }
        if index == crate::tree::properties::node_attribute_status::CHILDREN {
            read_scan_children(&item, &mut child_elements, &mut children_complete);
            continue;
        }
        if index == crate::tree::properties::node_attribute_status::TITLE_ELEMENT {
            texts[index] = read_title_element_text(&item, deadline, usage, &mut status);
            continue;
        }
        match crate::tree::properties::node_attribute_decode::text(index, &item, usage) {
            Some(value) if value.complete => {
                subrole_answered |=
                    index == crate::tree::properties::node_attribute_status::SUBROLE;
                texts[index] = Some(value.value);
            }
            Some(_) => {
                status.record_truncated(index);
                complete = false;
            }
            None if crate::tree::properties::node_attribute_decode::carries_no_text(
                index, &item,
            ) => {}
            None => {
                status.record_truncated(index);
                complete = false;
            }
        }
    }
    let role = texts[crate::tree::properties::node_attribute_status::ROLE].clone();
    let subrole = texts[crate::tree::properties::node_attribute_status::SUBROLE].clone();
    complete &= role.is_some();
    let wanted = role.as_deref() == Some("AXStaticText") || scan.reads_text();
    complete &= subrole_answered;
    let value = if scan_value_permitted(
        role.as_deref(),
        subrole.as_deref(),
        subrole_answered,
        wanted,
    ) {
        read_scan_value(element, deadline, usage, &mut complete, &mut status)
    } else {
        None
    };
    let canonical = role
        .as_deref()
        .map(|role| crate::tree::roles::ax_role_and_subrole_to_str(role, subrole.as_deref()));
    let mut children = Vec::new();
    let duplicate_column =
        canonical == Some("column") && agent_desktop_core::column_children_duplicate(parent_role);
    if !duplicate_column {
        for child in child_elements {
            children.push(scan_node_guarded(
                &child, scan, deadline, usage, canonical, ancestors,
            ));
        }
    } else {
        drop(child_elements);
    }
    children_complete &= children.iter().all(|child| child.complete);
    complete &= children_complete;
    let (evidence, label_complete) = scan_name_evidence(
        &texts,
        role.as_deref(),
        subrole.as_deref(),
        value.as_deref(),
        &children,
    );
    children_complete &= label_complete;
    complete &= label_complete;
    let name = match crate::tree::query::evidence_fields::name_field(
        &evidence,
        &status,
        role.as_deref(),
        children_complete,
    ) {
        LocatorField::Known(name) => Some(name),
        LocatorField::Absent => None,
        LocatorField::Unknown => {
            complete = false;
            None
        }
    };
    ancestors.pop();
    ScanNode {
        role,
        subrole,
        evidence,
        name,
        value,
        children,
        complete,
    }
}

fn scan_cycle_detected(ancestors: &[AXElement], element: &AXElement) -> bool {
    agent_desktop_core::ancestor_path_contains(
        ancestors.iter().map(|ancestor| ancestor.0 as usize),
        element.0 as usize,
    )
}

impl ScanNode {
    fn failed() -> Self {
        Self {
            role: None,
            subrole: None,
            evidence: NameEvidence::default(),
            name: None,
            value: None,
            children: Vec::new(),
            complete: false,
        }
    }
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

fn read_title_element_text(
    item: &CFType,
    deadline: std::time::Instant,
    usage: &mut crate::tree::observation_usage::ObservationUsage,
    status: &mut crate::tree::properties::node_attribute_status::NodeAttributeStatus,
) -> Option<String> {
    use crate::tree::properties::node_attribute_status::TITLE_ELEMENT;
    let Some(element) = crate::tree::properties::ax_value::retained_ax_element(item) else {
        status.record_truncated(TITLE_ELEMENT);
        return None;
    };
    let read = crate::tree::properties::attributes::copy_string_attr_bounded_result(
        &element, "AXTitle", deadline, usage,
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

fn read_scan_value(
    element: &AXElement,
    deadline: std::time::Instant,
    usage: &mut crate::tree::observation_usage::ObservationUsage,
    complete: &mut bool,
    status: &mut crate::tree::properties::node_attribute_status::NodeAttributeStatus,
) -> Option<String> {
    use crate::tree::properties::node_attribute_status::VALUE;
    let mask = crate::tree::properties::node_attribute_names::scan_value_mask();
    let (error, result) = crate::tree::properties::node_attribute_names::copy_node_attribute_values(
        element, mask, deadline,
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
            match crate::tree::properties::node_attribute_decode::text(VALUE, &item, usage) {
                Some(value) if value.complete => Some(value.value),
                Some(_) => {
                    status.record_truncated(VALUE);
                    *complete = false;
                    None
                }
                None => {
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

fn scan_name_evidence(
    texts: &[Option<String>; 23],
    role: Option<&str>,
    subrole: Option<&str>,
    value: Option<&str>,
    children: &[ScanNode],
) -> (NameEvidence, bool) {
    use crate::tree::properties::node_attribute_status::{
        DESCRIPTION, LABEL, PLACEHOLDER, TITLE, TITLE_ELEMENT,
    };
    let (child_label, label_complete) = scan_child_label(children);
    let evidence = NameEvidence {
        explicit_label: texts[LABEL].clone().or_else(|| {
            crate::tree::roles::accessible_name_from_subrole(subrole).map(str::to_owned)
        }),
        labelled_by_text: texts[TITLE_ELEMENT].clone(),
        native_title: texts[TITLE].clone(),
        static_value: (role == Some("AXStaticText"))
            .then(|| value.map(str::to_owned))
            .flatten(),
        child_label,
        placeholder: texts[PLACEHOLDER].clone(),
        description: texts[DESCRIPTION].clone(),
    };
    (evidence, label_complete)
}

fn scan_child_label(children: &[ScanNode]) -> (Option<String>, bool) {
    let cap = crate::tree::child_labels::MAX_LABEL_ELEMENTS;
    let mut labels = Vec::new();
    for child in children.iter().take(cap) {
        push_label(&mut labels, child);
        if matches!(child.role.as_deref(), Some("AXCell") | Some("AXGroup")) {
            for grandchild in child.children.iter().take(cap) {
                if grandchild.role.as_deref() == Some("AXStaticText") {
                    push_label(&mut labels, grandchild);
                }
            }
        }
    }
    let overflow = children.iter().skip(cap).any(scan_label_overflow)
        || children.iter().take(cap).any(|child| {
            matches!(child.role.as_deref(), Some("AXCell") | Some("AXGroup"))
                && child.children.iter().skip(cap).any(scan_label_overflow)
        });
    scan_child_label_result(labels, overflow)
}

fn scan_label_overflow(node: &ScanNode) -> bool {
    scan_label_text(node).is_some() || node.children.iter().any(scan_label_overflow)
}

fn scan_label_text(node: &ScanNode) -> Option<&str> {
    let title = node.evidence.native_title.as_deref();
    let text = match node.role.as_deref() {
        Some("AXStaticText") if node.subrole.as_deref() != Some("AXSecureTextField") => {
            node.value.as_deref().or(title)
        }
        Some("AXCell") | Some("AXGroup") => title,
        _ => None,
    }?;
    (!text.trim().is_empty()).then_some(text)
}

fn push_label(labels: &mut Vec<String>, node: &ScanNode) {
    if let Some(label) = scan_label_text(node)
        && !labels.iter().any(|existing| existing == label)
    {
        labels.push(label.to_owned());
    }
}

#[cfg(test)]
#[path = "deferred_scan_read_tests.rs"]
mod tests;
