use super::fake_action_seams::FakeActionSeams;
use crate::actions::{menu_path_request::MenuPathRequest, select_text_request::SelectTextRequest};
use crate::adapter::accessibility_window::AccessibilityWindow;
use crate::adapter::{
    ActionOps, InputOps, ObservationOps, minimal_accessibility_node, observed_tree,
};
use crate::locator::live_locator::{ObservationRequest, ObservationRoot, ObservedTree};
use crate::{
    AccessibilityNode, ActionRequest, ActionResult, AdapterError, AppInfo, Deadline,
    DeliverySemantics, ElementState, IdentifierEvidence, InteractionLease, LiveElement,
    LiveIdentity, LocatorField, NativeHandle, ProcessId, ProcessIdentity, Rect, RefEntry,
    RendererKind, SnapshotSurface, SurfaceInfo, WindowFilter, WindowInfo, WindowState,
};
use std::collections::HashMap;
use std::sync::Mutex;

pub(super) struct FakeAdapter {
    pub(super) started_ms: Mutex<Option<u64>>,
    pub(super) windows: Mutex<Vec<WindowInfo>>,
    pub(super) trees: Mutex<HashMap<String, AccessibilityNode>>,
    pub(super) reads: Mutex<Vec<String>>,
    pub(super) actions: Mutex<Vec<ActionRequest>>,
    pub(super) next_action: Mutex<Option<Result<ActionResult, AdapterError>>>,
    pub(super) seams: Mutex<FakeActionSeams>,
}

impl FakeAdapter {
    pub(super) fn new() -> Self {
        Self {
            started_ms: Mutex::new(Some(1_700_000_000_345)),
            windows: Mutex::new(vec![
                window("w-1", "Main", true),
                window("w-2", "Extra", false),
            ]),
            trees: Mutex::new(HashMap::from([
                ("w-1".into(), tree("Ready", "axtok1:run")),
                ("w-2".into(), tree("Other", "axtok1:other")),
            ])),
            reads: Mutex::new(Vec::new()),
            actions: Mutex::new(Vec::new()),
            next_action: Mutex::new(None),
            seams: Mutex::default(),
        }
    }
}

impl ObservationOps for FakeAdapter {
    fn list_apps(&self, _deadline: Deadline) -> Result<Vec<AppInfo>, AdapterError> {
        Ok(vec![app()])
    }

    fn process_started_ms(
        &self,
        pid: ProcessId,
        deadline: Deadline,
    ) -> Result<Option<u64>, AdapterError> {
        if pid != app().pid {
            let seams = self.seams.lock().unwrap();
            return seams.effects.reads.process_started_ms(pid, deadline);
        }
        Ok(*self.started_ms.lock().unwrap())
    }

    fn renderer_kind(
        &self,
        pid: ProcessId,
        _deadline: Deadline,
    ) -> Result<Option<RendererKind>, AdapterError> {
        assert_eq!(pid, app().pid);
        self.seams.lock().unwrap().effects.renderer.probe()
    }

    fn list_windows(
        &self,
        _filter: &WindowFilter,
        deadline: Deadline,
    ) -> Result<Vec<WindowInfo>, AdapterError> {
        if let Some(error) = self
            .seams
            .lock()
            .unwrap()
            .effects
            .reads
            .next_inventory_error(deadline)
        {
            return Err(error);
        }
        Ok(self.inventory())
    }

    fn cached_windows(&self, _app: &AppInfo) -> Result<Vec<WindowInfo>, AdapterError> {
        Ok(self
            .seams
            .lock()
            .unwrap()
            .effects
            .reads
            .cached_windows
            .clone())
    }

    fn list_accessibility_windows(
        &self,
        _app: &AppInfo,
        deadline: Deadline,
    ) -> Result<Vec<AccessibilityWindow>, AdapterError> {
        let mut seams = self.seams.lock().unwrap();
        seams
            .effects
            .reads
            .ax
            .list_with_kinds(&self.started_ms, deadline)
    }

    fn list_surfaces(
        &self,
        _process: ProcessIdentity,
        _deadline: Deadline,
    ) -> Result<Vec<SurfaceInfo>, AdapterError> {
        Ok(vec![SurfaceInfo {
            id: "w-2".into(),
            kind: "sheet".into(),
            title: Some("Extra".into()),
            item_count: Some(7),
            unclassified: Vec::new(),
        }])
    }

    fn retains_element_tokens(&self) -> bool {
        true
    }

    fn is_application_surface(&self, surface: SnapshotSurface) -> bool {
        surface == SnapshotSurface::Menubar
    }

    fn observe_tree(
        &self,
        root: ObservationRoot<'_>,
        request: &ObservationRequest,
    ) -> Result<ObservedTree, AdapterError> {
        {
            let renderer = &mut self.seams.lock().unwrap().effects.renderer;
            renderer
                .observation_flags
                .push(request.observation_mode.force_renderer_accessibility);
            renderer
                .rows_unread
                .push(request.observation_mode.leave_rows_unread);
        }
        match root {
            ObservationRoot::Window(window) => {
                self.reads.lock().unwrap().push(window.id.clone());
                let (on_read, fail, error) = {
                    let effects = &mut self.seams.lock().unwrap().effects;
                    effects
                        .reads
                        .window_budgets
                        .push(request.deadline.remaining_ms());
                    (
                        effects.on_read,
                        effects.fail_reads,
                        effects.reads.snapshot_errors.pop_front(),
                    )
                };
                if let Some(on_read) = on_read {
                    on_read(self);
                }
                if fail {
                    return Err(AdapterError::internal("window read failed"));
                }
                if let Some(error) = error {
                    return Err(error);
                }
                let tree = self
                    .trees
                    .lock()
                    .unwrap()
                    .get(&window.id)
                    .cloned()
                    .ok_or_else(|| {
                        AdapterError::new(
                            crate::ErrorCode::WindowNotFound,
                            "Missing fake window tree",
                        )
                    })?;
                super::fake_rows::observed_tree(&root, tree, request)
            }
            ObservationRoot::Application {
                app: owner,
                surface: SnapshotSurface::Menubar,
            } => {
                assert_eq!(owner.pid, app().pid);
                {
                    let mut seams = self.seams.lock().unwrap();
                    let reads = &mut seams.effects.reads;
                    reads.menubar.count += 1;
                    reads.menubar.budgets.push(request.deadline.remaining_ms());
                    if let Some(error) = reads
                        .menubar
                        .errors
                        .pop_front()
                        .or_else(|| reads.menubar.error.clone())
                    {
                        return Err(error);
                    }
                }
                observed_tree(&root, self.trees.lock().unwrap()["menubar"].clone())
            }
            ObservationRoot::Element { .. } => observed_tree(&root, button("axtok1:run")),
            _ => Err(AdapterError::not_supported("observe_tree")),
        }
    }

    fn resolve_element_strict(
        &self,
        entry: &RefEntry,
        _deadline: Deadline,
    ) -> Result<NativeHandle, AdapterError> {
        super::fake_strict::resolve(self, entry)
    }

    fn get_live_element(
        &self,
        handle: &NativeHandle,
        _deadline: Deadline,
    ) -> Result<LiveElement, AdapterError> {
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

    fn hit_test(
        &self,
        _handle: &NativeHandle,
        _point: crate::Point,
        _deadline: Deadline,
    ) -> Result<crate::adapter::hit_test::HitTestResult, AdapterError> {
        Ok(crate::adapter::hit_test::HitTestResult::ReachesTarget)
    }
}

fn field(value: Option<String>) -> LocatorField<String> {
    value.map_or(LocatorField::Absent, LocatorField::Known)
}

impl ActionOps for FakeAdapter {
    fn execute_action(
        &self,
        handle: &NativeHandle,
        request: ActionRequest,
        _lease: &InteractionLease,
    ) -> Result<ActionResult, AdapterError> {
        self.actions.lock().unwrap().push(request);
        let after = {
            let mut seams = self.seams.lock().unwrap();
            seams.effects.reads_at_action = Some(self.reads.lock().unwrap().len());
            seams.effects.last_token = handle
                .downcast_ref::<RefEntry>()
                .unwrap()
                .identity
                .retained_object
                .clone();
            seams.effects.on_action.take()
        };
        if let Some(after) = after {
            after(self);
        }
        self.next_action
            .lock()
            .unwrap()
            .take()
            .unwrap_or_else(|| Ok(ActionResult::delivered_unverified("click")))
    }

    fn press_menu_path(
        &self,
        request: &MenuPathRequest,
        _deadline: Deadline,
    ) -> Result<ActionResult, AdapterError> {
        let mut seams = self.seams.lock().unwrap();
        let result = seams
            .menu_result
            .take()
            .unwrap_or_else(|| Ok(ActionResult::delivered_unverified("press_menu_path")))?;
        if result.disposition() != DeliverySemantics::NotDelivered {
            seams.menus.push(request.clone());
            if let Some(id) = seams.menu_focus.take() {
                for window in self.windows.lock().unwrap().iter_mut() {
                    window.state.is_focused = window.id == id;
                }
                self.trees.lock().unwrap().get_mut(&id).unwrap().children[0].children[0]
                    .identity
                    .name = Some("Done".into());
            }
            let after = seams.effects.on_action.take();
            drop(seams);
            if let Some(after) = after {
                after(self);
            }
        }
        Ok(result)
    }

    fn select_text(
        &self,
        handle: &NativeHandle,
        request: &SelectTextRequest,
        _deadline: Deadline,
    ) -> Result<ActionResult, AdapterError> {
        let entry = handle.downcast_ref::<RefEntry>().unwrap();
        let mut seams = self.seams.lock().unwrap();
        let result = seams
            .text_result
            .take()
            .unwrap_or_else(|| Ok(ActionResult::delivered_unverified("select_text")))?;
        if result.disposition() != DeliverySemantics::NotDelivered {
            seams.selections.push((entry.clone(), request.clone()));
        }
        Ok(result)
    }
}

impl InputOps for FakeAdapter {}

pub(super) fn app() -> AppInfo {
    AppInfo {
        name: "Fixture".into(),
        pid: ProcessId::new(42),
        bundle_id: Some("org.example.fixture".into()),
        process_instance: Some("fixture-instance".into()),
        presentation: None,
    }
}

pub(super) fn window(id: &str, title: &str, focused: bool) -> WindowInfo {
    let app = app();
    WindowInfo {
        id: id.into(),
        title: title.into(),
        app: app.name,
        pid: app.pid,
        process_instance: app.process_instance,
        bounds: Some(Rect {
            x: 0.0,
            y: 0.0,
            width: 100.0,
            height: 100.0,
        }),
        state: WindowState {
            is_focused: focused,
            visible: Some(true),
            ..WindowState::default()
        },
    }
}

pub(super) fn tree(text: &str, token: &str) -> AccessibilityNode {
    let mut window = minimal_accessibility_node("window", "Fixture");
    let mut group = minimal_accessibility_node("group", "Panel");
    let mut label = minimal_accessibility_node("statictext", text);
    label.identity.retained_object = Some(format!("{token}:text"));
    group.children = vec![label, button(token)];
    window.children = vec![group];
    window
}

pub(super) fn button(token: &str) -> AccessibilityNode {
    let mut node = minimal_accessibility_node("button", "Run");
    node.identity.retained_object = Some(token.into());
    node.presentation.bounds = Some(Rect {
        x: 1.0,
        y: 1.0,
        width: 20.0,
        height: 20.0,
    });
    node.presentation.available_actions = vec![crate::actions::capability::CLICK.into()];
    node
}
