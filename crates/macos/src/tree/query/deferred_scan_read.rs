use crate::tree::AXElement;
use agent_desktop_core::DeferredRowScan;
use core_foundation::{array::CFArray, base::CFType};

pub(super) struct ScanNode {
    pub(super) role: Option<String>,
    pub(super) subrole: Option<String>,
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
    if !usage.claim_node() {
        return ScanNode::failed();
    }
    let mut texts: [Option<String>; 23] = Default::default();
    let mut child_elements = Vec::new();
    let mut complete = true;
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
            continue;
        }
        if let Some(error) = crate::tree::properties::node_attribute_decode::slot_error(&item) {
            complete &= crate::tree::properties::ax_absence::is_absent_attribute_error(error);
            continue;
        }
        if index == crate::tree::properties::node_attribute_status::CHILDREN {
            read_scan_children(&item, &mut child_elements, &mut complete);
            continue;
        }
        if index == crate::tree::properties::node_attribute_status::TITLE_ELEMENT {
            texts[index] = read_title_element_text(&item, deadline, usage, &mut complete);
            continue;
        }
        match crate::tree::properties::node_attribute_decode::text(index, &item, usage) {
            Some(value) if value.complete => texts[index] = Some(value.value),
            Some(_) => complete = false,
            None if crate::tree::properties::node_attribute_decode::carries_no_text(
                index, &item,
            ) => {}
            None => complete = false,
        }
    }
    let role = texts[crate::tree::properties::node_attribute_status::ROLE].clone();
    let subrole = texts[crate::tree::properties::node_attribute_status::SUBROLE].clone();
    complete &= role.is_some();
    let value = read_scan_value(
        element,
        role.as_deref(),
        subrole.as_deref(),
        scan,
        deadline,
        usage,
        &mut complete,
    );
    let canonical = role
        .as_deref()
        .map(|role| crate::tree::roles::ax_role_and_subrole_to_str(role, subrole.as_deref()));
    let mut children = Vec::new();
    let duplicate_column =
        canonical == Some("column") && agent_desktop_core::column_children_duplicate(parent_role);
    if !duplicate_column {
        for child in child_elements {
            children.push(scan_node(&child, scan, deadline, usage, canonical));
        }
    } else {
        drop(child_elements);
    }
    complete &= children.iter().all(|child| child.complete);
    let name = scan_name(&texts, role.as_deref(), value.as_deref(), &children);
    ScanNode {
        role,
        subrole,
        name,
        value,
        children,
        complete,
    }
}

impl ScanNode {
    fn failed() -> Self {
        Self {
            role: None,
            subrole: None,
            name: None,
            value: None,
            children: Vec::new(),
            complete: false,
        }
    }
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
    complete: &mut bool,
) -> Option<String> {
    let Some(element) = crate::tree::properties::ax_value::retained_ax_element(item) else {
        *complete = false;
        return None;
    };
    let read = crate::tree::properties::attributes::copy_string_attr_bounded_result(
        &element, "AXTitle", deadline, usage,
    );
    match read {
        Ok(Some(value)) if value.complete => Some(value.value),
        Ok(_) => {
            *complete = false;
            None
        }
        Err(error) => {
            *complete &= crate::tree::properties::ax_absence::is_absent_attribute_error(error);
            None
        }
    }
}

fn read_scan_value(
    element: &AXElement,
    role: Option<&str>,
    subrole: Option<&str>,
    scan: &DeferredRowScan,
    deadline: std::time::Instant,
    usage: &mut crate::tree::observation_usage::ObservationUsage,
    complete: &mut bool,
) -> Option<String> {
    let secure = role == Some("AXSecureTextField") || subrole == Some("AXSecureTextField");
    let wanted = role == Some("AXStaticText") || scan.reads_text();
    if secure || !wanted {
        return None;
    }
    let mask = crate::tree::properties::node_attribute_names::scan_value_mask();
    let (error, result) = crate::tree::properties::node_attribute_names::copy_node_attribute_values(
        element, mask, deadline,
    );
    if error != accessibility_sys::kAXErrorSuccess || result.is_null() {
        if !result.is_null() {
            drop(crate::tree::properties::cf_type::created_cf_array(result));
        }
        *complete &= crate::tree::properties::ax_absence::is_absent_attribute_error(error);
        return None;
    }
    let Some(values) = crate::tree::properties::cf_type::created_cf_array(result) else {
        *complete = false;
        return None;
    };
    match values.into_iter().next() {
        Some(item) if crate::tree::properties::node_attribute_decode::is_null(&item) => None,
        Some(item) => {
            if let Some(error) = crate::tree::properties::node_attribute_decode::slot_error(&item) {
                *complete &= crate::tree::properties::ax_absence::is_absent_attribute_error(error);
                return None;
            }
            match crate::tree::properties::node_attribute_decode::text(
                crate::tree::properties::node_attribute_status::VALUE,
                &item,
                usage,
            ) {
                Some(value) if value.complete => Some(value.value),
                Some(_) => {
                    *complete = false;
                    None
                }
                None => {
                    *complete = false;
                    None
                }
            }
        }
        None => {
            *complete = false;
            None
        }
    }
}

fn scan_name(
    texts: &[Option<String>; 23],
    role: Option<&str>,
    value: Option<&str>,
    children: &[ScanNode],
) -> Option<String> {
    use crate::tree::properties::node_attribute_status::{
        DESCRIPTION, LABEL, PLACEHOLDER, TITLE, TITLE_ELEMENT,
    };
    let direct = [LABEL, TITLE_ELEMENT, TITLE]
        .into_iter()
        .filter_map(|index| texts[index].as_deref())
        .find(|text| !text.trim().is_empty());
    if let Some(name) = direct {
        return Some(name.to_owned());
    }
    if role == Some("AXStaticText")
        && let Some(value) = value.filter(|value| !value.trim().is_empty())
    {
        return Some(value.to_owned());
    }
    let mut labels = Vec::new();
    for child in children
        .iter()
        .take(crate::tree::child_labels::MAX_LABEL_ELEMENTS)
    {
        if let Some(name) = child.name.as_deref().filter(|name| !name.trim().is_empty())
            && !labels.iter().any(|existing| existing == name)
        {
            labels.push(name.to_owned());
        }
    }
    if !labels.is_empty() {
        return Some(labels.join(" "));
    }
    [PLACEHOLDER, DESCRIPTION]
        .into_iter()
        .filter_map(|index| texts[index].as_deref())
        .find(|text| !text.trim().is_empty())
        .map(str::to_owned)
}
