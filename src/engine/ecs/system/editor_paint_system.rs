use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

use crate::engine::ecs::component::{
    ColorComponent, DataComponent, DataValue, EditorComponent, EditorInteractionMode,
    EmissiveComponent, LayoutComponent, OptionComponent, OverlayComponent, RaycastableComponent,
    RenderableComponent, SelectableComponent, SelectionComponent, SerializeComponent,
    StyleComponent, TransformComponent, TransformGizmoComponent,
};
use crate::engine::ecs::system::editor::context::{
    EDITOR_WORKSPACE_ASSET_SELECTION_CHANGED, EDITOR_WORKSPACE_COLOR_SELECTION_CHANGED,
    EditorContextState, set_editor_interaction_mode,
};
use crate::engine::ecs::system::editor_paint_system_state_manager::{
    ACTIVE_COLOR_WELL_SELECTOR, COLOR_PANEL_ROOT_SELECTOR, COLOR_PANEL_SELECTION_SELECTOR,
    PaintEvent, PaintState, PaintTool, is_paint_active, paint_tool_from_item, reduce_paint_state,
};
use crate::engine::ecs::system::editor_system::select_editor_target;
use crate::engine::ecs::system::grid_gesture::{GridGestureSession, GridGestureTool};
use crate::engine::ecs::system::grid_system::GridAddress;
use crate::engine::ecs::system::grid_system::{
    CapturedGrid, GridSnapResult, GridSpawnSpec, GridStep, GridSystem,
    remap_grid_rotation_to_surface_up,
};
use crate::engine::ecs::system::object_placement_preview::{
    PlacementKind, PlacementPreviewSession, PlacementPreviewStyle, commit_preview,
    create_preview_shell, update_preview_pose,
};
use crate::engine::ecs::system::paint_placement::{
    PlacementError, resolve_surface_aligned_pose_from_frame, resolve_surface_placement_frame,
};
use crate::engine::ecs::{
    ComponentId, EventSignal, IntentValue, RxWorld, Signal, SignalEmitter, SignalKind, World,
};
use crate::scripting::object::Value;
use crate::scripting::module_calls;

const PAINT_PANEL_ROOT_SELECTOR: &str = "#paint_panel_root";
const PAINT_TOOL_SELECTION_SELECTOR: &str = "#paint_tool_selection";
const PAINT_SNAP_SELECTION_SELECTOR: &str = "#paint_snap_selection";
const PAINT_STATUS_WRAP_SELECTOR: &str = "#paint_status_wrap";
const PANEL_STATUS_VALUE_SELECTOR: &str = "#paint_panel_status_value";
const RUNTIME_UI_ROOT_NAME: &str = "editor_runtime_ui_root";
const EDITOR_WORKSPACE_GRIDS_CHANGED: &str = "EditorWorkspaceGridsChanged";

fn paint_perf(label: &str, start: Instant, detail: impl AsRef<str>) {
    eprintln!(
        "🎨⏱️ paint_perf {label} took {:?} {}",
        start.elapsed(),
        detail.as_ref()
    );
}

#[derive(Debug, Clone)]
pub struct PaintAssetTemplate {
    pub key: String,
    pub title: String,
    /// The MMS module file that exports the asset function.
    pub module_path: std::path::PathBuf,
    pub export_name: String,
    pub param_names: Vec<String>,
}

#[derive(Debug, Clone, Default)]
struct PaintStrokeRuntime {
    active: bool,
    captured_renderable: Option<ComponentId>,
    non_grid_placed: bool,
    last_grid_step: Option<GridStep>,
    last_placed_position: Option<[f32; 3]>,
    preview_session: Option<PlacementPreviewSession>,
    grid_gesture: Option<GridGestureSession>,
    /// Additional per-cell previews. The start-cell preview remains in
    /// `preview_session` for compatibility with the existing Grid Tool path.
    grid_previews: HashMap<GridAddress, PlacementPreviewSession>,
    debug_markers: Option<PaintStrokeDebugMarkers>,
}

#[derive(Debug, Clone, Copy)]
struct PaintStrokeDebugMarkers {
    start: ComponentId,
    mapped: ComponentId,
    selected_grid_snap: Option<ComponentId>,
    actual_paint_snap: Option<ComponentId>,
}

#[derive(Debug, Clone, Copy)]
struct PaintGridDiagnostic {
    owner_transform: ComponentId,
    spacing: f32,
    local_point: [f32; 3],
    address: [i32; 2],
    snapped_world: [f32; 3],
}

fn paint_grid_diagnostic_trace(diagnostic: Option<PaintGridDiagnostic>) -> String {
    match diagnostic {
        Some(diagnostic) => format!(
            "owner={:?},spacing={:.6},local={:?},address={:?},snapped={:?}",
            diagnostic.owner_transform,
            diagnostic.spacing,
            diagnostic.local_point,
            diagnostic.address,
            diagnostic.snapped_world,
        ),
        None => "none".to_string(),
    }
}

fn paint_stroke_debug_enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| {
        let value = std::env::var("MITTENS_DEBUG_PAINT_STROKE").unwrap_or_default();
        matches!(
            value.trim().to_ascii_lowercase().as_str(),
            "1" | "true" | "yes" | "on"
        )
    })
}

fn transform_debug_point(matrix: [[f32; 4]; 4], point: [f32; 3]) -> [f32; 3] {
    [
        matrix[0][0] * point[0] + matrix[1][0] * point[1] + matrix[2][0] * point[2] + matrix[3][0],
        matrix[0][1] * point[0] + matrix[1][1] * point[1] + matrix[2][1] * point[2] + matrix[3][1],
        matrix[0][2] * point[0] + matrix[1][2] * point[1] + matrix[2][2] * point[2] + matrix[3][2],
    ]
}

fn paint_grid_diagnostic(
    active: crate::engine::ecs::system::grid_system::ActiveGrid,
    point_world: [f32; 3],
) -> PaintGridDiagnostic {
    let local_point = transform_debug_point(active.inverse_world, point_world);
    let snapped = GridSystem::snap_hit(&active, point_world);
    PaintGridDiagnostic {
        owner_transform: active.owner_transform,
        spacing: active.spacing,
        local_point,
        address: snapped.step.cell,
        snapped_world: snapped.point_world,
    }
}

fn selected_grid_diagnostic(
    world: &World,
    grid_system: &GridSystem,
    editor_context: &EditorContextState,
    point_world: [f32; 3],
) -> Option<PaintGridDiagnostic> {
    let owner = editor_context.active_grid_owner_transform?;
    grid_system
        .active_grid_for_owner_transform(world, owner)
        .map(|active| paint_grid_diagnostic(active, point_world))
}

fn actual_paint_grid_diagnostic(
    world: &World,
    grid_system: &GridSystem,
    renderable: ComponentId,
    point_world: [f32; 3],
) -> Option<PaintGridDiagnostic> {
    grid_system
        .grid_hit_context_for_renderable(world, renderable)
        .map(|active| paint_grid_diagnostic(active, point_world))
}

fn spawn_paint_debug_marker(
    world: &mut World,
    emit: &mut dyn SignalEmitter,
    name: &str,
    point_world: [f32; 3],
    color_rgba: [f32; 4],
    scale: f32,
) -> ComponentId {
    let root = world.add_component_boxed_named(
        name,
        Box::new(
            TransformComponent::new()
                .with_position(point_world[0], point_world[1], point_world[2])
                .with_scale(scale, scale, scale),
        ),
    );
    let serialize = world.add_component(SerializeComponent::off());
    let selectable = world.add_component(SelectableComponent::off());
    let overlay = world.add_component(OverlayComponent::new());
    let renderable = world.add_component(RenderableComponent::sphere());
    let raycastable = world.add_component(RaycastableComponent::disabled());
    let color = world.add_component(ColorComponent::rgba(
        color_rgba[0],
        color_rgba[1],
        color_rgba[2],
        color_rgba[3],
    ));
    let emissive = world.add_component(EmissiveComponent::on());
    let _ = world.add_child(root, serialize);
    let _ = world.add_child(root, selectable);
    let _ = world.add_child(root, overlay);
    let _ = world.add_child(overlay, renderable);
    let _ = world.add_child(renderable, raycastable);
    let _ = world.add_child(renderable, color);
    let _ = world.add_child(renderable, emissive);
    world.init_component_tree(root, emit);
    root
}

fn update_paint_debug_marker(
    world: &mut World,
    emit: &mut dyn SignalEmitter,
    marker: ComponentId,
    point_world: [f32; 3],
) {
    let Some(transform) = world.get_component_by_id_as_mut::<TransformComponent>(marker) else {
        return;
    };
    transform.transform.translation = point_world;
    transform.transform.recompute_model();
    emit.push_intent_now(
        marker,
        IntentValue::UpdateTransform {
            component_id: marker,
            translation: point_world,
            rotation_quat_xyzw: transform.transform.rotation,
            scale: transform.transform.scale,
        },
    );
}

impl PaintStrokeDebugMarkers {
    fn spawn(
        world: &mut World,
        emit: &mut dyn SignalEmitter,
        mapped_point: [f32; 3],
        selected_grid: Option<PaintGridDiagnostic>,
        actual_paint_grid: Option<PaintGridDiagnostic>,
    ) -> Self {
        Self {
            start: spawn_paint_debug_marker(
                world,
                emit,
                "paint_debug_start_green",
                mapped_point,
                [0.15, 1.0, 0.25, 1.0],
                0.085,
            ),
            mapped: spawn_paint_debug_marker(
                world,
                emit,
                "paint_debug_mapped_magenta",
                mapped_point,
                [1.0, 0.1, 0.85, 1.0],
                0.065,
            ),
            selected_grid_snap: selected_grid.map(|diagnostic| {
                spawn_paint_debug_marker(
                    world,
                    emit,
                    "paint_debug_selected_grid_cyan",
                    diagnostic.snapped_world,
                    [0.05, 0.95, 1.0, 1.0],
                    0.06,
                )
            }),
            actual_paint_snap: actual_paint_grid.map(|diagnostic| {
                spawn_paint_debug_marker(
                    world,
                    emit,
                    "paint_debug_actual_snap_yellow",
                    diagnostic.snapped_world,
                    [1.0, 0.85, 0.05, 1.0],
                    0.045,
                )
            }),
        }
    }

    fn update(
        &self,
        world: &mut World,
        emit: &mut dyn SignalEmitter,
        mapped_point: [f32; 3],
        selected_grid: Option<PaintGridDiagnostic>,
        actual_paint_grid: Option<PaintGridDiagnostic>,
    ) {
        update_paint_debug_marker(world, emit, self.mapped, mapped_point);
        if let (Some(marker), Some(diagnostic)) = (self.selected_grid_snap, selected_grid) {
            update_paint_debug_marker(world, emit, marker, diagnostic.snapped_world);
        }
        if let (Some(marker), Some(diagnostic)) = (self.actual_paint_snap, actual_paint_grid) {
            update_paint_debug_marker(world, emit, marker, diagnostic.snapped_world);
        }
    }

    fn remove(self, emit: &mut dyn SignalEmitter) {
        for marker in [
            Some(self.start),
            Some(self.mapped),
            self.selected_grid_snap,
            self.actual_paint_snap,
        ]
        .into_iter()
        .flatten()
        {
            emit.push_intent_now(
                marker,
                IntentValue::RemoveSubtree {
                    component_id: marker,
                },
            );
        }
    }
}

#[derive(Debug, Default)]
pub struct EditorPaintSystem {
    installed_editor_roots: HashSet<ComponentId>,
    shared_panel_handlers_installed: bool,
    shared_state: Arc<Mutex<PaintState>>,
    shared_templates: Arc<Mutex<Vec<PaintAssetTemplate>>>,
    pending_effects: Arc<Mutex<Vec<PaintEffectRequest>>>,
    stroke_runtimes: Arc<Mutex<Vec<Arc<Mutex<PaintStrokeRuntime>>>>>,
}

/// A paint event has already updated the reactive state, but its world mutation
/// needs the frame-owned renderer assets.  Keep this request data-only so the
/// borrow remains explicit and scoped to `SystemWorld::process_signals`.
#[derive(Debug, Clone)]
struct PaintEffectRequest {
    panel_query_root: ComponentId,
    grid_system: GridSystem,
    templates: Arc<Mutex<Vec<PaintAssetTemplate>>>,
    editor_context_state: Arc<Mutex<EditorContextState>>,
    stroke_runtime: Option<Arc<Mutex<PaintStrokeRuntime>>>,
    old_state: PaintState,
    new_state: PaintState,
    event: PaintEvent,
}

impl EditorPaintSystem {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn install_scoped_handlers_for_editor(
        &mut self,
        rx: &mut RxWorld,
        world: &World,
        grid_system: GridSystem,
        editor_root: ComponentId,
        panel_query_root: ComponentId,
        editor_context_state: Arc<Mutex<EditorContextState>>,
        templates: Vec<PaintAssetTemplate>,
    ) {
        *self
            .shared_templates
            .lock()
            .expect("paint templates mutex poisoned") = templates;

        if !self.shared_panel_handlers_installed {
            self.shared_panel_handlers_installed = true;
            install_shared_panel_handlers(
                rx,
                world,
                panel_query_root,
                grid_system.clone(),
                Arc::clone(&self.shared_state),
                Arc::clone(&editor_context_state),
                Arc::clone(&self.shared_templates),
                Arc::clone(&self.pending_effects),
                Arc::clone(&self.stroke_runtimes),
            );
            bootstrap_paint_state(world, panel_query_root, &self.shared_state);
        }

        if self.installed_editor_roots.contains(&editor_root) {
            return;
        }
        self.installed_editor_roots.insert(editor_root);

        let stroke_runtime = Arc::new(Mutex::new(PaintStrokeRuntime::default()));
        self.stroke_runtimes
            .lock()
            .expect("paint stroke runtimes mutex poisoned")
            .push(Arc::clone(&stroke_runtime));
        install_editor_scene_handlers(
            rx,
            editor_root,
            panel_query_root,
            grid_system,
            Arc::clone(&self.shared_state),
            editor_context_state,
            Arc::clone(&self.shared_templates),
            Arc::clone(&self.pending_effects),
            stroke_runtime,
        );
    }

    /// Executes effects queued by reactive handlers immediately after their
    /// source event, while `SystemWorld` owns the sole mutable RenderAssets
    /// borrow for this frame.
    pub fn process_pending_effects(
        &mut self,
        world: &mut World,
        render_assets: &mut crate::engine::graphics::RenderAssets,
        emit: &mut dyn SignalEmitter,
    ) {
        let requests = std::mem::take(
            &mut *self
                .pending_effects
                .lock()
                .expect("paint effects mutex poisoned"),
        );
        for request in requests {
            apply_paint_side_effects(
                world,
                render_assets,
                emit,
                request.panel_query_root,
                &request.grid_system,
                &request.templates,
                &request.editor_context_state,
                &request.old_state,
                &request.new_state,
                &request.event,
                request.stroke_runtime.as_ref(),
            );
        }
    }
}

fn install_shared_panel_handlers(
    rx: &mut RxWorld,
    world: &World,
    panel_query_root: ComponentId,
    grid_system: GridSystem,
    paint_state: Arc<Mutex<PaintState>>,
    editor_context_state: Arc<Mutex<EditorContextState>>,
    templates: Arc<Mutex<Vec<PaintAssetTemplate>>>,
    pending_effects: Arc<Mutex<Vec<PaintEffectRequest>>>,
    stroke_runtimes: Arc<Mutex<Vec<Arc<Mutex<PaintStrokeRuntime>>>>>,
) {
    let _ = world;

    let state = Arc::clone(&paint_state);
    let ctx = Arc::clone(&editor_context_state);
    let tpl = Arc::clone(&templates);
    let pending = Arc::clone(&pending_effects);
    let asset_grid_system = grid_system.clone();
    rx.add_handler_closure_named(
        SignalKind::DataEvent,
        panel_query_root,
        Some("paint_system".to_string()),
        move |world, emit, signal| {
            let Some(EventSignal::DataEvent { name, payload }) = signal.event.as_ref() else {
                return;
            };
            if name != EDITOR_WORKSPACE_ASSET_SELECTION_CHANGED {
                return;
            }

            let component = *payload;
            let label = component.and_then(|id| label_from_component_id(world, id));
            let event = PaintEvent::AssetSelectionChanged {
                item: label,
                component,
            };
            enqueue_paint_event(
                world,
                panel_query_root,
                &asset_grid_system,
                &tpl,
                &state,
                &ctx,
                None,
                &event,
                &pending,
            );
        },
    );

    let state = Arc::clone(&paint_state);
    let ctx = Arc::clone(&editor_context_state);
    let tpl = Arc::clone(&templates);
    let pending = Arc::clone(&pending_effects);
    rx.add_handler_closure_named(
        SignalKind::SelectionChanged,
        panel_query_root,
        Some("paint_system".to_string()),
        move |world, emit, signal| {
            let Some(ref event) = signal.event else { return };
            let EventSignal::SelectionChanged {
                selection_root,
                selected_component,
                selected_payload,
                ..
            } = event else { return };

            let component = selected_payload.or(*selected_component);
            let label = component.and_then(|id| label_from_component_id(world, id));

            if let Some(id) = component {
                if label.is_none() {
                    if let Some(rec) = world.get_component_record(id) {
                        let dc = world.get_component_by_id_as::<DataComponent>(id);
                        let has_dc = dc.is_some();
                        let entries_str = dc.map(|d| format!("{:?}", d.entries())).unwrap_or_default();
                        if PAINT_DEBUG_LOGS {
                            eprintln!("paint_debug bridge: label missing for component={id:?} type={} name={:?} has_DataComponent={} entries={}", rec.component_type, rec.name, has_dc, entries_str);
                        }
                    } else {
                        if PAINT_DEBUG_LOGS {
                            eprintln!("paint_debug bridge: component={id:?} has no record");
                        }
                    }
                }
            }

            let is_tool = world
                .find_component(panel_query_root, PAINT_TOOL_SELECTION_SELECTOR)
                .is_some_and(|root| root == *selection_root);

            if PAINT_DEBUG_LOGS {
                println!(
                    "paint_debug bridge SelectionChanged is_tool={is_tool} selection_root={selection_root:?} component={component:?} label={label:?}",
                );
            }
            if world.component_label(*selection_root) == Some("editor_panel_layout_selection") {
                let event = PaintEvent::PanelFocusChanged {
                    focused_panel: *selected_component,
                };
                enqueue_paint_event(
                    world,
                    panel_query_root,
                    &grid_system,
                    &tpl,
                    &state,
                    &ctx,
                    None,
                    &event,
                    &pending,
                );
                return;
            }
            if world.component_label(*selection_root) == Some("editor_settings_selection") {
                let editor = ctx
                    .lock()
                    .expect("editor context mutex poisoned")
                    .active_editor;
                rollback_all_paint_strokes(world, emit, &stroke_runtimes);
                enqueue_paint_event(
                    world,
                    panel_query_root,
                    &grid_system,
                    &tpl,
                    &state,
                    &ctx,
                    None,
                    &PaintEvent::ActiveEditorChanged { editor },
                    &pending,
                );
                return;
            }
            if is_tool {
                let event = PaintEvent::ToolSelectionChanged {
                    tool: paint_tool_from_item(label.clone()),
                    item: label,
                    component,
                };
                rollback_all_paint_strokes(world, emit, &stroke_runtimes);
                enqueue_paint_event(
                    world,
                    panel_query_root,
                    &grid_system,
                    &tpl,
                    &state,
                    &ctx,
                    None,
                    &event,
                    &pending,
                );
                return;
            }

            let is_snap = world
                .find_component(panel_query_root, PAINT_SNAP_SELECTION_SELECTOR)
                .is_some_and(|root| root == *selection_root);
            if is_snap {
                let event = PaintEvent::SnapSelectionChanged {
                    enabled: label.as_deref() != Some("no"),
                };
                enqueue_paint_event(
                    world,
                    panel_query_root,
                    &grid_system,
                    &tpl,
                    &state,
                    &ctx,
                    None,
                    &event,
                    &pending,
                );
                return;
            }

            let is_color = world
                .find_component(panel_query_root, COLOR_PANEL_SELECTION_SELECTOR)
                .is_some_and(|root| root == *selection_root);
            if is_color {
                let rgba = component.and_then(|id| rgba_from_payload(world, id));
                if let Some(runtime_ui_root) = world.all_components().find(|&component_id| {
                    world.parent_of(component_id).is_none()
                        && world.component_label(component_id) == Some(RUNTIME_UI_ROOT_NAME)
                }) {
                    emit.push_event(
                        runtime_ui_root,
                        EventSignal::DataEvent {
                            name: EDITOR_WORKSPACE_COLOR_SELECTION_CHANGED.to_string(),
                            payload: component,
                        },
                    );
                }
                let event = PaintEvent::ColorSelectionChanged {
                    item: label,
                    component,
                    rgba,
                };
                enqueue_paint_event(
                    world,
                    panel_query_root,
                    &grid_system,
                    &tpl,
                    &state,
                    &ctx,
                    None,
                    &event,
                    &pending,
                );
            }
        },
    );
}

fn install_editor_scene_handlers(
    rx: &mut RxWorld,
    editor_root: ComponentId,
    panel_query_root: ComponentId,
    grid_system: GridSystem,
    paint_state: Arc<Mutex<PaintState>>,
    editor_context_state: Arc<Mutex<EditorContextState>>,
    templates: Arc<Mutex<Vec<PaintAssetTemplate>>>,
    pending_effects: Arc<Mutex<Vec<PaintEffectRequest>>>,
    stroke_runtime: Arc<Mutex<PaintStrokeRuntime>>,
) {
    for signal_kind in [
        SignalKind::SelectionChanged,
        SignalKind::Click,
        SignalKind::DragStart,
        SignalKind::DragMove,
        SignalKind::DragEnd,
    ] {
        let state = Arc::clone(&paint_state);
        let editor_context = Arc::clone(&editor_context_state);
        let shared_templates = Arc::clone(&templates);
        let runtime = Arc::clone(&stroke_runtime);
        let pending_effects = Arc::clone(&pending_effects);
        let grid_system = grid_system.clone();
        rx.add_handler_closure_named(
            signal_kind,
            editor_root,
            Some("paint_system".to_string()),
            move |world, emit, signal| {
                let Some(event) =
                    paint_event_from_editor_signal(world, editor_root, panel_query_root, signal)
                else {
                    return;
                };

                enqueue_paint_event(
                    world,
                    panel_query_root,
                    &grid_system,
                    &shared_templates,
                    &state,
                    &editor_context,
                    Some(&runtime),
                    &event,
                    &pending_effects,
                );
            },
        );
    }
}

fn enqueue_paint_event(
    world: &mut World,
    panel_query_root: ComponentId,
    grid_system: &GridSystem,
    templates: &Arc<Mutex<Vec<PaintAssetTemplate>>>,
    paint_state: &Arc<Mutex<PaintState>>,
    editor_context_state: &Arc<Mutex<EditorContextState>>,
    stroke_runtime: Option<&Arc<Mutex<PaintStrokeRuntime>>>,
    event: &PaintEvent,
    pending_effects: &Arc<Mutex<Vec<PaintEffectRequest>>>,
) {
    let total_start = Instant::now();
    if PAINT_DEBUG_LOGS {
        eprintln!("paint_debug handle_paint_event event={event:?}");
    }
    let reduce_start = Instant::now();
    let (old_state, new_state) = {
        let mut state = paint_state.lock().expect("paint state mutex poisoned");
        let old_state = state.clone();
        let new_state = reduce_paint_state(&old_state, event);
        *state = new_state.clone();
        if PAINT_DEBUG_LOGS {
            eprintln!("paint_debug   old={old_state:?} new={new_state:?}");
        }
        (old_state, new_state)
    };
    paint_perf(
        "enqueue_paint_event.reduce",
        reduce_start,
        format!("event={event:?}"),
    );

    pending_effects
        .lock()
        .expect("paint effects mutex poisoned")
        .push(PaintEffectRequest {
            panel_query_root,
            grid_system: grid_system.clone(),
            templates: Arc::clone(templates),
            editor_context_state: Arc::clone(editor_context_state),
            stroke_runtime: stroke_runtime.cloned(),
            old_state,
            new_state,
            event: event.clone(),
        });
    paint_perf(
        "enqueue_paint_event.total",
        total_start,
        format!("event={event:?}"),
    );
}

fn bootstrap_paint_state(
    world: &World,
    panel_query_root: ComponentId,
    paint_state: &Arc<Mutex<PaintState>>,
) {
    let mut events = Vec::new();

    if let Some(tool_event) = bootstrap_selection_event(
        world,
        panel_query_root,
        PAINT_TOOL_SELECTION_SELECTOR,
        |selection, w| {
            let label = label_from_selected_payload(w, selection);
            PaintEvent::ToolSelectionChanged {
                tool: paint_tool_from_item(label.clone()),
                item: label,
                component: selection.selected_component,
            }
        },
    ) {
        events.push(tool_event);
    }

    if let Some(color_event) = bootstrap_selection_event(
        world,
        panel_query_root,
        COLOR_PANEL_SELECTION_SELECTOR,
        |selection, w| {
            let component = selection.selected_payload.or(selection.selected_component);
            PaintEvent::ColorSelectionChanged {
                item: component.and_then(|id| label_from_component_id(w, id)),
                component,
                rgba: component.and_then(|id| rgba_from_payload(w, id)),
            }
        },
    ) {
        events.push(color_event);
    }

    if let Some(snap_event) = bootstrap_selection_event(
        world,
        panel_query_root,
        PAINT_SNAP_SELECTION_SELECTOR,
        |selection, w| PaintEvent::SnapSelectionChanged {
            enabled: label_from_selected_payload(w, selection).as_deref() != Some("no"),
        },
    ) {
        events.push(snap_event);
    }

    let state_str;
    {
        let mut state = paint_state.lock().expect("paint state mutex poisoned");
        for event in &events {
            *state = reduce_paint_state(&state, event);
        }
        // If the tool selection component exists but has no selected item,
        // default to FreeDraw. The MMS template creates the selection
        // component but doesn't set an initial selection.
        if matches!(state.selected_tool, PaintTool::Unknown(None)) {
            *state = reduce_paint_state(
                &state,
                &PaintEvent::ToolSelectionChanged {
                    tool: PaintTool::FreeDraw,
                    item: Some("FreeDraw".to_string()),
                    component: None,
                },
            );
        }
        if state.selected_color.is_none() {
            state.selected_color = Some([1.0, 1.0, 1.0, 1.0]);
        }
        state_str = format!("{state:?}");
    }
    if PAINT_DEBUG_LOGS {
        eprintln!("paint_debug bootstrap_paint_state done -> {}", state_str);
    }
}

fn label_from_component_id(world: &World, id: ComponentId) -> Option<String> {
    if let Some(data) = world.get_component_by_id_as::<DataComponent>(id) {
        if let Some(DataValue::Text(label)) = data.get("label") {
            return Some(label.clone());
        }
    }
    None
}

fn label_from_selected_payload(world: &World, selection: &SelectionComponent) -> Option<String> {
    let payload_id = selection.selected_payload?;
    label_from_component_id(world, payload_id)
}

fn rgba_from_payload(world: &World, id: ComponentId) -> Option<[f32; 4]> {
    let data = world.get_component_by_id_as::<DataComponent>(id)?;
    let DataValue::Text(text) = data.get("rgba")? else {
        return None;
    };
    let parts: Vec<&str> = text.split(',').collect();
    if parts.len() != 4 {
        return None;
    }
    let mut rgba = [0.0; 4];
    for (idx, value) in parts.iter().enumerate() {
        rgba[idx] = value.parse::<f32>().ok()?;
    }
    Some(rgba)
}

fn bootstrap_selection_event<F>(
    world: &World,
    panel_query_root: ComponentId,
    selector: &str,
    event_builder: F,
) -> Option<PaintEvent>
where
    F: FnOnce(&SelectionComponent, &World) -> PaintEvent,
{
    let selection_root = world.find_component(panel_query_root, selector)?;
    let selection = world.get_component_by_id_as::<SelectionComponent>(selection_root)?;
    Some(event_builder(selection, world))
}

fn paint_event_from_editor_signal(
    world: &World,
    editor_root: ComponentId,
    panel_query_root: ComponentId,
    signal: &Signal,
) -> Option<PaintEvent> {
    let event = match signal.event.as_ref()? {
        EventSignal::SelectionChanged {
            selection_root,
            selected_component,
            ..
        } if *selection_root == editor_root => Some(PaintEvent::EditorSelectionChanged {
            editor: editor_root,
            component: *selected_component,
        }),
        EventSignal::Click {
            renderable,
            hit_point,
            ..
        } => eligible_scene_hit(world, editor_root, panel_query_root, *renderable).then_some(
            PaintEvent::SceneClick {
                editor: editor_root,
                renderable: *renderable,
                hit_point: *hit_point,
            },
        ),
        EventSignal::DragStart {
            renderable,
            hit_point,
            ..
        } => eligible_scene_hit(world, editor_root, panel_query_root, *renderable).then_some(
            PaintEvent::StrokeStarted {
                editor: editor_root,
                renderable: *renderable,
                hit_point: *hit_point,
            },
        ),
        EventSignal::DragMove {
            renderable,
            hit_point,
            ..
        } => eligible_scene_hit(world, editor_root, panel_query_root, *renderable).then_some(
            PaintEvent::StrokeMoved {
                editor: editor_root,
                renderable: *renderable,
                hit_point: *hit_point,
            },
        ),
        EventSignal::DragEnd { .. } => Some(PaintEvent::StrokeEnded {
            editor: editor_root,
        }),
        _ => None,
    };

    event
}

fn apply_paint_side_effects(
    world: &mut World,
    render_assets: &mut crate::engine::graphics::RenderAssets,
    emit: &mut dyn SignalEmitter,
    panel_query_root: ComponentId,
    grid_system: &GridSystem,
    templates: &Arc<Mutex<Vec<PaintAssetTemplate>>>,
    editor_context_state: &Arc<Mutex<EditorContextState>>,
    _old_state: &PaintState,
    new_state: &PaintState,
    event: &PaintEvent,
    stroke_runtime: Option<&Arc<Mutex<PaintStrokeRuntime>>>,
) {
    let total_start = Instant::now();
    if let PaintEvent::ColorSelectionChanged {
        rgba: Some(rgba), ..
    } = event
    {
        update_active_color_well(world, panel_query_root, *rgba);
    }
    update_last_scene_interacted_editor(world, editor_context_state, event);
    enter_paint_mode_for_activation(
        world,
        panel_query_root,
        editor_context_state,
        event,
        new_state,
    );
    let editor_context = current_editor_context(editor_context_state);
    grid_system.sync_paint_raycast_targets(
        world,
        emit,
        editor_context.interaction_mode == EditorInteractionMode::Paint,
    );
    let active_editor = event_active_editor(event).or(editor_context.active_editor);
    trace_paint_stroke_event(
        world,
        grid_system,
        new_state,
        &editor_context,
        event,
        active_editor,
    );
    paint_perf(
        "apply_paint_side_effects.context",
        total_start,
        format!("event={event:?} active_editor={active_editor:?}"),
    );
    let mut status_override = None;
    if matches!(
        event,
        PaintEvent::AssetSelectionChanged { .. }
            | PaintEvent::ToolSelectionChanged { .. }
            | PaintEvent::SnapSelectionChanged { .. }
            | PaintEvent::ActiveEditorChanged { .. }
    ) {
        if let Some(runtime) = stroke_runtime {
            rollback_paint_stroke(world, emit, runtime);
        }
    }
    let templates_start = Instant::now();
    let templates_lock = templates.lock().expect("paint templates mutex poisoned");
    let templates = &*templates_lock;
    paint_perf(
        "apply_paint_side_effects.clone_templates",
        templates_start,
        format!("count={}", templates.len()),
    );

    let event_specific_start = Instant::now();
    match event {
        PaintEvent::SceneClick {
            editor,
            renderable,
            hit_point,
        } if Some(*editor) == active_editor => {
            status_override = handle_scene_click(
                world,
                render_assets,
                emit,
                *editor,
                panel_query_root,
                grid_system,
                templates,
                new_state,
                &editor_context,
                stroke_runtime,
                *renderable,
                *hit_point,
            );
        }
        PaintEvent::StrokeStarted {
            editor,
            renderable,
            hit_point,
        } if Some(*editor) == active_editor => {
            if let Some(runtime) = stroke_runtime {
                let mut runtime = runtime.lock().expect("paint stroke runtime mutex poisoned");
                if let Some(markers) = runtime.debug_markers.take() {
                    markers.remove(emit);
                }
                if let Some(mut context) = resolve_paint_context(
                    world,
                    grid_system,
                    *editor,
                    panel_query_root,
                    new_state,
                    &editor_context,
                    templates,
                ) {
                    // A Paint-only grid BVH hit chooses the grid captured by this stroke. This
                    // keeps all managed grids usable as start surfaces without mutating editor
                    // selection or relying on the previously selected grid.
                    if let Some(hit_grid) = grid_system
                        .grid_hit_context_for_renderable(world, *renderable)
                        .and_then(|active| grid_system.capture_grid(world, active))
                    {
                        context.selected_grid = Some(hit_grid);
                    }
                    let preview_session = start_preview_session_for_tool(
                        world,
                        render_assets,
                        emit,
                        *editor,
                        *renderable,
                        *hit_point,
                        new_state.selected_tool.clone(),
                        &context,
                        &editor_context,
                    );
                    let grid_gesture = context.grid_for_snap().and_then(|grid| {
                        let address = GridSystem::address_for_point(&grid, *hit_point)?;
                        let tool = match new_state.selected_tool {
                            PaintTool::FreeDraw => GridGestureTool::FreeDraw,
                            PaintTool::Line => GridGestureTool::Line,
                            PaintTool::SprayCan => GridGestureTool::Spray,
                            _ => return None,
                        };
                        // Drag events currently expose the raycaster only to
                        // the gesture layer. Until that identity is threaded
                        // through PaintEvent, the captured renderable is the
                        // stable compatibility key used by this editor-local
                        // runtime.
                        let mut session =
                            GridGestureSession::new(*renderable, grid, tool, 1, address);
                        let _ = session.update(address);
                        Some(session)
                    });
                    let selected_grid =
                        selected_grid_diagnostic(world, grid_system, &editor_context, *hit_point);
                    let actual_paint_grid =
                        actual_paint_grid_diagnostic(world, grid_system, *renderable, *hit_point);
                    let debug_markers = paint_stroke_debug_enabled().then(|| {
                        PaintStrokeDebugMarkers::spawn(
                            world,
                            emit,
                            *hit_point,
                            selected_grid,
                            actual_paint_grid,
                        )
                    });
                    if paint_stroke_debug_enabled() {
                        let selected_grid_trace = paint_grid_diagnostic_trace(selected_grid);
                        let actual_paint_grid_trace =
                            paint_grid_diagnostic_trace(actual_paint_grid);
                        eprintln!(
                            "paint_stroke_trace layer=paint phase=runtime_start editor={editor:?} tool={:?} captured_renderable={renderable:?} preview_root={:?} selected_grid=({selected_grid_trace}) actual_paint_grid=({actual_paint_grid_trace})",
                            new_state.selected_tool,
                            preview_session
                                .as_ref()
                                .map(|session| session.preview_root_component_id),
                        );
                    }
                    *runtime = PaintStrokeRuntime {
                        active: true,
                        captured_renderable: Some(*renderable),
                        non_grid_placed: false,
                        last_grid_step: None,
                        last_placed_position: None,
                        preview_session,
                        grid_gesture,
                        grid_previews: HashMap::new(),
                        debug_markers,
                    };
                } else {
                    *runtime = PaintStrokeRuntime::default();
                }
            }
        }
        PaintEvent::StrokeMoved {
            editor,
            renderable,
            hit_point,
        } if Some(*editor) == active_editor => {
            status_override = handle_stroke_move(
                world,
                render_assets,
                emit,
                *editor,
                panel_query_root,
                grid_system,
                templates,
                new_state,
                &editor_context,
                stroke_runtime,
                *renderable,
                *hit_point,
            );
            if paint_stroke_debug_enabled()
                && let Some(runtime) = stroke_runtime
                && let Ok(runtime) = runtime.lock()
                && let Some(markers) = runtime.debug_markers
            {
                let selected_grid =
                    selected_grid_diagnostic(world, grid_system, &editor_context, *hit_point);
                let actual_paint_grid =
                    actual_paint_grid_diagnostic(world, grid_system, *renderable, *hit_point);
                markers.update(world, emit, *hit_point, selected_grid, actual_paint_grid);
            }
        }
        PaintEvent::StrokeEnded { .. } => {
            if let Some(runtime) = stroke_runtime {
                let mut runtime = runtime.lock().expect("paint stroke runtime mutex poisoned");
                if let Some(session) = runtime.preview_session.take() {
                    if paint_stroke_debug_enabled() {
                        eprintln!(
                            "paint_stroke_trace layer=paint phase=commit preview_root={:?} placement_kind={:?} captured_grid={:?}",
                            session.preview_root_component_id,
                            session.placement_kind,
                            session.grid_owner_transform,
                        );
                    }
                    commit_preview(world, session.preview_root_component_id);
                    retain_paint_preview_grid_binding(world, &session);
                    if session.placement_kind == PlacementKind::Grid {
                        let _ = grid_system.set_grid_hidden(
                            world,
                            emit,
                            session.preview_root_component_id,
                            false,
                        );
                        grid_system.mark_dirty();
                        emit.push_event(
                            panel_query_root,
                            EventSignal::DataEvent {
                                name: EDITOR_WORKSPACE_GRIDS_CHANGED.to_string(),
                                payload: Some(session.active_editor),
                            },
                        );
                        select_editor_target(
                            world,
                            emit,
                            session.active_editor,
                            session.preview_root_component_id,
                            false,
                        );
                    }
                    status_override = Some("paint placed".to_string());
                }
                for (_, session) in runtime.grid_previews.drain() {
                    commit_preview(world, session.preview_root_component_id);
                    retain_paint_preview_grid_binding(world, &session);
                }
                if let Some(markers) = runtime.debug_markers.take() {
                    markers.remove(emit);
                }
                *runtime = PaintStrokeRuntime::default();
            }
        }
        _ => {}
    }
    paint_perf(
        "apply_paint_side_effects.event_specific",
        event_specific_start,
        format!("event={event:?} status_override={status_override:?}"),
    );
    if paint_stroke_debug_enabled() {
        eprintln!(
            "paint_stroke_trace layer=paint phase=effect event={event:?} status={status_override:?}"
        );
    }

    let update_status_start = Instant::now();
    update_paint_status(
        world,
        emit,
        active_editor,
        panel_query_root,
        grid_system,
        new_state,
        &editor_context,
        status_override,
    );
    paint_perf(
        "apply_paint_side_effects.update_status",
        update_status_start,
        format!("event={event:?}"),
    );
    paint_perf(
        "apply_paint_side_effects.total",
        total_start,
        format!("event={event:?}"),
    );
}

fn update_active_color_well(world: &mut World, panel_query_root: ComponentId, rgba: [f32; 4]) {
    let Some(well) = world.find_component(panel_query_root, ACTIVE_COLOR_WELL_SELECTOR) else {
        return;
    };
    let style = world.children_of(well).iter().copied().find(|&child| {
        world
            .get_component_by_id_as::<StyleComponent>(child)
            .is_some()
    });
    if let Some(style) = style
        && let Some(style) = world.get_component_by_id_as_mut::<StyleComponent>(style)
    {
        style.background_color = Some(rgba);
    }

    let mut current = Some(well);
    while let Some(component) = current {
        if let Some(layout) = world.get_component_by_id_as_mut::<LayoutComponent>(component) {
            layout.mark_dirty();
            break;
        }
        if let Some(layout_id) = world.children_of(component).iter().copied().find(|&child| {
            world
                .get_component_by_id_as::<LayoutComponent>(child)
                .is_some()
        }) && let Some(layout) = world.get_component_by_id_as_mut::<LayoutComponent>(layout_id)
        {
            layout.mark_dirty();
            break;
        }
        current = world.parent_of(component);
    }
}

/// Paint owns the scene-placement gesture contract.  Switch modes as soon as
/// Paint is focused or a tool is chosen, before the next pointer gesture can
/// be interpreted by the selection handler.
fn enter_paint_mode_for_activation(
    world: &mut World,
    panel_query_root: ComponentId,
    editor_context_state: &Arc<Mutex<EditorContextState>>,
    event: &PaintEvent,
    paint_state: &PaintState,
) {
    let paint_panel_root = world.find_component(panel_query_root, PAINT_PANEL_ROOT_SELECTOR);
    let valid_tool = !matches!(paint_state.selected_tool, PaintTool::Unknown(_));
    let should_activate = valid_tool
        && (matches!(event, PaintEvent::ToolSelectionChanged { .. })
            || matches!(event, PaintEvent::PanelFocusChanged { focused_panel } if *focused_panel == paint_panel_root));
    if !should_activate {
        return;
    }
    let editor_root = editor_context_state
        .lock()
        .expect("editor context mutex poisoned")
        .active_editor;
    let Some(editor_root) = editor_root else {
        return;
    };
    editor_context_state
        .lock()
        .expect("editor context mutex poisoned")
        .active_editor = Some(editor_root);
    set_editor_interaction_mode(world, editor_context_state, EditorInteractionMode::Paint);
}

fn rollback_paint_stroke(
    world: &mut World,
    emit: &mut dyn SignalEmitter,
    runtime: &Arc<Mutex<PaintStrokeRuntime>>,
) {
    let mut runtime = runtime.lock().expect("paint stroke runtime mutex poisoned");
    if let Some(session) = runtime.preview_session.take() {
        let _ = world.remove_component_subtree(session.preview_root_component_id);
    }
    for (_, session) in runtime.grid_previews.drain() {
        let _ = world.remove_component_subtree(session.preview_root_component_id);
    }
    if let Some(markers) = runtime.debug_markers.take() {
        markers.remove(emit);
    }
    *runtime = PaintStrokeRuntime::default();
}

fn rollback_all_paint_strokes(
    world: &mut World,
    emit: &mut dyn SignalEmitter,
    stroke_runtimes: &Arc<Mutex<Vec<Arc<Mutex<PaintStrokeRuntime>>>>>,
) {
    let runtimes = stroke_runtimes
        .lock()
        .expect("paint stroke runtimes mutex poisoned")
        .clone();
    for runtime in &runtimes {
        rollback_paint_stroke(world, emit, runtime);
    }
}

fn retain_paint_preview_grid_binding(world: &mut World, session: &PlacementPreviewSession) -> bool {
    if session.placement_kind != PlacementKind::PaintAsset {
        return false;
    }
    let Some(grid_owner) = session.grid_owner_transform else {
        return false;
    };
    GridSystem::bind_transform_to_grid(world, session.preview_root_component_id, grid_owner)
}

fn current_editor_context(
    editor_context_state: &Arc<Mutex<EditorContextState>>,
) -> EditorContextState {
    editor_context_state
        .lock()
        .expect("editor context mutex poisoned")
        .clone()
}

fn event_active_editor(event: &PaintEvent) -> Option<ComponentId> {
    match event {
        PaintEvent::ActiveEditorChanged { editor } => *editor,
        PaintEvent::WorldPanelSelectionChanged { editor, .. } => *editor,
        PaintEvent::EditorSelectionChanged { editor, .. }
        | PaintEvent::SceneClick { editor, .. }
        | PaintEvent::StrokeStarted { editor, .. }
        | PaintEvent::StrokeMoved { editor, .. }
        | PaintEvent::StrokeEnded { editor } => Some(*editor),
        PaintEvent::ColorSelectionChanged { .. } | PaintEvent::SnapSelectionChanged { .. } => None,
        PaintEvent::AssetSelectionChanged { .. }
        | PaintEvent::ToolSelectionChanged { .. }
        | PaintEvent::PanelFocusChanged { .. } => None,
    }
}

fn trace_paint_stroke_event(
    world: &World,
    grid_system: &GridSystem,
    paint_state: &PaintState,
    editor_context: &EditorContextState,
    event: &PaintEvent,
    active_editor: Option<ComponentId>,
) {
    if !paint_stroke_debug_enabled() {
        return;
    }
    let (phase, renderable, point_world) = match event {
        PaintEvent::StrokeStarted {
            renderable,
            hit_point,
            ..
        } => ("start", Some(*renderable), Some(*hit_point)),
        PaintEvent::StrokeMoved {
            renderable,
            hit_point,
            ..
        } => ("move", Some(*renderable), Some(*hit_point)),
        PaintEvent::StrokeEnded { .. } => ("end", None, None),
        PaintEvent::SceneClick {
            renderable,
            hit_point,
            ..
        } => ("click", Some(*renderable), Some(*hit_point)),
        PaintEvent::ToolSelectionChanged { .. } => ("tool_changed", None, None),
        PaintEvent::AssetSelectionChanged { .. } => ("asset_changed", None, None),
        PaintEvent::ColorSelectionChanged { .. } => ("color_changed", None, None),
        PaintEvent::SnapSelectionChanged { .. } => ("snap_changed", None, None),
        PaintEvent::PanelFocusChanged { .. } => ("focus_changed", None, None),
        PaintEvent::ActiveEditorChanged { .. } => ("active_editor_changed", None, None),
        PaintEvent::WorldPanelSelectionChanged { .. } => ("world_selection_changed", None, None),
        PaintEvent::EditorSelectionChanged { .. } => ("editor_selection_changed", None, None),
    };
    let selected_grid = point_world
        .and_then(|point| selected_grid_diagnostic(world, grid_system, editor_context, point));
    let actual_paint_grid = renderable.zip(point_world).and_then(|(renderable, point)| {
        actual_paint_grid_diagnostic(world, grid_system, renderable, point)
    });
    let selected_grid_trace = paint_grid_diagnostic_trace(selected_grid);
    let actual_paint_grid_trace = paint_grid_diagnostic_trace(actual_paint_grid);
    eprintln!(
        "paint_stroke_trace layer=paint phase={phase} editor={active_editor:?} tool={:?} stroke={:?} renderable={renderable:?} mapped={point_world:?} selected_grid=({selected_grid_trace}) actual_paint_grid=({actual_paint_grid_trace})",
        paint_state.selected_tool, paint_state.stroke,
    );
}

fn random_offset_xz(max_dist: f32) -> [f32; 3] {
    use std::sync::atomic::{AtomicU32, Ordering};
    static SEED: AtomicU32 = AtomicU32::new(987654321);

    let mut x = SEED.load(Ordering::Relaxed);
    if x == 0 {
        x = 987654321;
    }
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    SEED.store(x, Ordering::Relaxed);

    let r1 = ((x & 0xffff) as f32) / 65535.0; // [0, 1]

    let mut y = x.wrapping_mul(1103515245).wrapping_add(12345);
    if y == 0 {
        y = 123456789;
    }
    y ^= y << 13;
    y ^= y >> 17;
    y ^= y << 5;
    let r2 = ((y & 0xffff) as f32) / 65535.0; // [0, 1]

    let r = r1.sqrt() * max_dist;
    let theta = r2 * 2.0 * std::f32::consts::PI;

    [r * theta.cos(), 0.0, r * theta.sin()]
}

fn find_painted_asset_root(world: &World, start: ComponentId) -> Option<ComponentId> {
    let mut cur = Some(start);
    while let Some(node) = cur {
        if world.component_label(node) == Some("painted_asset_raycastable") {
            return Some(node);
        }
        cur = world.parent_of(node);
    }
    None
}

fn handle_free_draw_click(
    world: &mut World,
    emit: &mut dyn SignalEmitter,
    editor_root: ComponentId,
    context: &PaintContext<'_>,
    stroke_runtime: Option<&Arc<Mutex<PaintStrokeRuntime>>>,
    renderable: ComponentId,
    hit_point: [f32; 3],
) -> Option<String> {
    let _ = (
        world,
        emit,
        editor_root,
        context,
        stroke_runtime,
        renderable,
        hit_point,
    );
    None
}

fn handle_free_draw_stroke_move(
    world: &mut World,
    emit: &mut dyn SignalEmitter,
    editor_root: ComponentId,
    context: &PaintContext<'_>,
    stroke_runtime: Option<&Arc<Mutex<PaintStrokeRuntime>>>,
    renderable: ComponentId,
    hit_point: [f32; 3],
) -> Option<String> {
    let runtime = stroke_runtime?;
    let mut runtime = runtime.lock().expect("paint stroke runtime mutex poisoned");
    if !runtime.active {
        return None;
    }
    let captured_grid = runtime.grid_gesture.as_ref()?.grid;
    let still_same_grid = context
        .grid_system
        .active_grid_for_owner_transform(world, captured_grid.owner_transform)
        .and_then(|active| context.grid_system.capture_grid(world, active))
        == Some(captured_grid);
    if !still_same_grid {
        if let Some(session) = runtime.preview_session.take() {
            let _ = world.remove_component_subtree(session.preview_root_component_id);
        }
        for (_, session) in runtime.grid_previews.drain() {
            let _ = world.remove_component_subtree(session.preview_root_component_id);
        }
        *runtime = PaintStrokeRuntime::default();
        return Some("grid paint cancelled: grid changed".to_string());
    }
    if runtime
        .captured_renderable
        .is_some_and(|captured| captured != renderable)
    {
        return None;
    }

    let Some(session) = runtime.preview_session.as_mut() else {
        return None;
    };
    let grid_snap = match session.grid_owner_transform {
        Some(owner) => context
            .grid_system
            .active_grid_for_owner_transform(world, owner)
            .map(|grid| GridSystem::snap_hit(&grid, hit_point)),
        None => context.grid_snap(world, renderable, hit_point),
    };
    let frame = match resolve_surface_placement_frame(world, renderable, hit_point, grid_snap) {
        Ok(frame) => frame,
        Err(_) => return None,
    };
    let pose = resolve_surface_aligned_pose_from_frame(&frame, session.local_min_z).ok()?;
    update_preview_pose(world, emit, session.preview_root_component_id, pose);
    session.last_valid_placement_frame = Some(frame);
    Some(match session.placement_kind {
        PlacementKind::PaintAsset => format!(
            "paint preview: {}",
            context
                .asset
                .map(|asset| asset.title.as_str())
                .unwrap_or("asset")
        ),
        PlacementKind::Grid => "grid preview".to_string(),
    })
}

fn handle_spray_can_click(
    world: &mut World,
    render_assets: &mut crate::engine::graphics::RenderAssets,
    emit: &mut dyn SignalEmitter,
    editor_root: ComponentId,
    context: &PaintContext<'_>,
    stroke_runtime: Option<&Arc<Mutex<PaintStrokeRuntime>>>,
    renderable: ComponentId,
    hit_point: [f32; 3],
) -> Option<String> {
    // Grid-aware clicks are created by the drag lifecycle's start preview and
    // committed at release.  Suppress the compatibility Click event that the
    // gesture system emits after a zero-distance drag.
    if context.grid_for_snap().is_some() {
        return None;
    }
    let asset = context.asset?;
    let runtime = stroke_runtime?;
    let mut runtime = runtime.lock().expect("paint stroke runtime mutex poisoned");
    if runtime.non_grid_placed {
        return None;
    }
    runtime.non_grid_placed = true;
    runtime.last_placed_position = Some(hit_point);

    let offset = random_offset_xz(1.5);
    let offset_hit_point = [
        hit_point[0] + offset[0],
        hit_point[1] + offset[1],
        hit_point[2] + offset[2],
    ];

    Some(place_asset(
        world,
        render_assets,
        emit,
        context.destination_editor,
        renderable,
        offset_hit_point,
        asset,
        context.selected_color,
        None,
    ))
}

fn handle_spray_can_stroke_move(
    world: &mut World,
    render_assets: &mut crate::engine::graphics::RenderAssets,
    emit: &mut dyn SignalEmitter,
    editor_root: ComponentId,
    context: &PaintContext<'_>,
    stroke_runtime: Option<&Arc<Mutex<PaintStrokeRuntime>>>,
    renderable: ComponentId,
    hit_point: [f32; 3],
) -> Option<String> {
    let asset = context.asset?;
    let runtime = stroke_runtime?;
    let mut runtime = runtime.lock().expect("paint stroke runtime mutex poisoned");
    if !runtime.active {
        return None;
    }
    if runtime
        .captured_renderable
        .is_some_and(|captured| captured != renderable)
    {
        return None;
    }

    let dist = if let Some(last_pos) = runtime.last_placed_position {
        let dx = hit_point[0] - last_pos[0];
        let dy = hit_point[1] - last_pos[1];
        let dz = hit_point[2] - last_pos[2];
        (dx * dx + dy * dy + dz * dz).sqrt()
    } else {
        f32::MAX
    };

    if dist >= 0.5 {
        runtime.last_placed_position = Some(hit_point);

        let offset = random_offset_xz(1.5);
        let offset_hit_point = [
            hit_point[0] + offset[0],
            hit_point[1] + offset[1],
            hit_point[2] + offset[2],
        ];

        Some(place_asset(
            world,
            render_assets,
            emit,
            context.destination_editor,
            renderable,
            offset_hit_point,
            asset,
            context.selected_color,
            None,
        ))
    } else {
        None
    }
}

fn handle_erase_click(
    world: &mut World,
    _emit: &mut dyn SignalEmitter,
    _editor_root: ComponentId,
    _context: &PaintContext<'_>,
    stroke_runtime: Option<&Arc<Mutex<PaintStrokeRuntime>>>,
    renderable: ComponentId,
    _hit_point: [f32; 3],
) -> Option<String> {
    let runtime = stroke_runtime?;
    let mut runtime = runtime.lock().expect("paint stroke runtime mutex poisoned");
    if runtime.non_grid_placed {
        return None;
    }
    runtime.non_grid_placed = true;

    if let Some(target_root) = find_painted_asset_root(world, renderable) {
        if world.remove_component_subtree(target_root).is_ok() {
            Some("erased asset".to_string())
        } else {
            None
        }
    } else {
        None
    }
}

fn handle_erase_stroke_move(
    world: &mut World,
    _emit: &mut dyn SignalEmitter,
    _editor_root: ComponentId,
    _context: &PaintContext<'_>,
    stroke_runtime: Option<&Arc<Mutex<PaintStrokeRuntime>>>,
    renderable: ComponentId,
    _hit_point: [f32; 3],
) -> Option<String> {
    let runtime = stroke_runtime?;
    let runtime = runtime.lock().expect("paint stroke runtime mutex poisoned");
    if !runtime.active {
        return None;
    }

    if let Some(target_root) = find_painted_asset_root(world, renderable) {
        if world.remove_component_subtree(target_root).is_ok() {
            return Some("erased asset".to_string());
        }
    }
    None
}

fn handle_line_click(
    _world: &mut World,
    _emit: &mut dyn SignalEmitter,
    _editor_root: ComponentId,
    _context: &PaintContext<'_>,
    _stroke_runtime: Option<&Arc<Mutex<PaintStrokeRuntime>>>,
    _renderable: ComponentId,
    _hit_point: [f32; 3],
) -> Option<String> {
    None
}

fn handle_line_stroke_move(
    _world: &mut World,
    _emit: &mut dyn SignalEmitter,
    _editor_root: ComponentId,
    _context: &PaintContext<'_>,
    _stroke_runtime: Option<&Arc<Mutex<PaintStrokeRuntime>>>,
    _renderable: ComponentId,
    _hit_point: [f32; 3],
) -> Option<String> {
    None
}

fn handle_color_click(
    world: &mut World,
    emit: &mut dyn SignalEmitter,
    _editor_root: ComponentId,
    context: &PaintContext<'_>,
    _stroke_runtime: Option<&Arc<Mutex<PaintStrokeRuntime>>>,
    renderable: ComponentId,
    _hit_point: [f32; 3],
) -> Option<String> {
    if apply_color_to_renderable(world, emit, renderable, context.selected_color) {
        Some("color applied".to_string())
    } else {
        Some("color inactive: hit target is not renderable".to_string())
    }
}

fn handle_color_stroke_move(
    _world: &mut World,
    _emit: &mut dyn SignalEmitter,
    _editor_root: ComponentId,
    _context: &PaintContext<'_>,
    _stroke_runtime: Option<&Arc<Mutex<PaintStrokeRuntime>>>,
    _renderable: ComponentId,
    _hit_point: [f32; 3],
) -> Option<String> {
    None
}

fn handle_scene_click(
    world: &mut World,
    render_assets: &mut crate::engine::graphics::RenderAssets,
    emit: &mut dyn SignalEmitter,
    editor_root: ComponentId,
    panel_query_root: ComponentId,
    grid_system: &GridSystem,
    templates: &[PaintAssetTemplate],
    paint_state: &PaintState,
    editor_context: &EditorContextState,
    stroke_runtime: Option<&Arc<Mutex<PaintStrokeRuntime>>>,
    renderable: ComponentId,
    hit_point: [f32; 3],
) -> Option<String> {
    let start = Instant::now();
    let context = resolve_paint_context(
        world,
        grid_system,
        editor_root,
        panel_query_root,
        paint_state,
        editor_context,
        templates,
    )?;
    paint_perf(
        "handle_scene_click.resolve_context",
        start,
        format!("tool={:?}", paint_state.selected_tool),
    );

    let apply_tool_start = Instant::now();
    let result = match paint_state.selected_tool {
        PaintTool::FreeDraw => handle_free_draw_click(
            world,
            emit,
            editor_root,
            &context,
            stroke_runtime,
            renderable,
            hit_point,
        ),
        PaintTool::GridTool => None,
        PaintTool::SprayCan => handle_spray_can_click(
            world,
            render_assets,
            emit,
            editor_root,
            &context,
            stroke_runtime,
            renderable,
            hit_point,
        ),
        PaintTool::Erase => handle_erase_click(
            world,
            emit,
            editor_root,
            &context,
            stroke_runtime,
            renderable,
            hit_point,
        ),
        PaintTool::Line => handle_line_click(
            world,
            emit,
            editor_root,
            &context,
            stroke_runtime,
            renderable,
            hit_point,
        ),
        PaintTool::Color => handle_color_click(
            world,
            emit,
            editor_root,
            &context,
            stroke_runtime,
            renderable,
            hit_point,
        ),
        PaintTool::Fill => None,
        PaintTool::Unknown(_) => None,
    };
    paint_perf(
        "handle_scene_click.apply_tool",
        apply_tool_start,
        format!("tool={:?} result={result:?}", paint_state.selected_tool),
    );
    paint_perf(
        "handle_scene_click.total",
        start,
        format!("tool={:?} result={result:?}", paint_state.selected_tool),
    );
    result
}

fn handle_stroke_move(
    world: &mut World,
    render_assets: &mut crate::engine::graphics::RenderAssets,
    emit: &mut dyn SignalEmitter,
    editor_root: ComponentId,
    panel_query_root: ComponentId,
    grid_system: &GridSystem,
    templates: &[PaintAssetTemplate],
    paint_state: &PaintState,
    editor_context: &EditorContextState,
    stroke_runtime: Option<&Arc<Mutex<PaintStrokeRuntime>>>,
    renderable: ComponentId,
    hit_point: [f32; 3],
) -> Option<String> {
    let start = Instant::now();
    let context = resolve_paint_context(
        world,
        grid_system,
        editor_root,
        panel_query_root,
        paint_state,
        editor_context,
        templates,
    )?;
    if let Some(status) = handle_grid_aware_stroke_move(
        world,
        render_assets,
        emit,
        editor_root,
        &context,
        stroke_runtime,
        renderable,
        hit_point,
    ) {
        return Some(status);
    }
    paint_perf(
        "handle_stroke_move.resolve_context",
        start,
        format!("tool={:?}", paint_state.selected_tool),
    );

    let apply_tool_start = Instant::now();
    let result = match paint_state.selected_tool {
        PaintTool::FreeDraw => handle_free_draw_stroke_move(
            world,
            emit,
            editor_root,
            &context,
            stroke_runtime,
            renderable,
            hit_point,
        ),
        PaintTool::GridTool => handle_free_draw_stroke_move(
            world,
            emit,
            editor_root,
            &context,
            stroke_runtime,
            renderable,
            hit_point,
        ),
        PaintTool::SprayCan => handle_spray_can_stroke_move(
            world,
            render_assets,
            emit,
            editor_root,
            &context,
            stroke_runtime,
            renderable,
            hit_point,
        ),
        PaintTool::Erase => handle_erase_stroke_move(
            world,
            emit,
            editor_root,
            &context,
            stroke_runtime,
            renderable,
            hit_point,
        ),
        PaintTool::Line => handle_line_stroke_move(
            world,
            emit,
            editor_root,
            &context,
            stroke_runtime,
            renderable,
            hit_point,
        ),
        PaintTool::Color => handle_color_stroke_move(
            world,
            emit,
            editor_root,
            &context,
            stroke_runtime,
            renderable,
            hit_point,
        ),
        PaintTool::Fill => None,
        PaintTool::Unknown(_) => None,
    };
    paint_perf(
        "handle_stroke_move.apply_tool",
        apply_tool_start,
        format!("tool={:?} result={result:?}", paint_state.selected_tool),
    );
    paint_perf(
        "handle_stroke_move.total",
        start,
        format!("tool={:?} result={result:?}", paint_state.selected_tool),
    );
    result
}

/// Reconciles the cell previews owned by an active grid gesture.  This is kept
/// before the legacy tool handlers so no-grid Free Draw/Spray retain their
/// surface-space behaviour.
fn handle_grid_aware_stroke_move(
    world: &mut World,
    render_assets: &mut crate::engine::graphics::RenderAssets,
    emit: &mut dyn SignalEmitter,
    editor_root: ComponentId,
    context: &PaintContext<'_>,
    stroke_runtime: Option<&Arc<Mutex<PaintStrokeRuntime>>>,
    renderable: ComponentId,
    hit_point: [f32; 3],
) -> Option<String> {
    let runtime = stroke_runtime?;
    let mut runtime = runtime.lock().expect("paint stroke runtime mutex poisoned");
    if !runtime.active {
        return None;
    }
    let (grid, added, targets, tool, start) = {
        let gesture = runtime.grid_gesture.as_mut()?;
        let address = GridSystem::address_for_point(&gesture.grid, hit_point)?;
        let added = gesture.update(address);
        (
            gesture.grid,
            added,
            gesture.current_targets(),
            gesture.tool,
            gesture.start,
        )
    };

    if tool == GridGestureTool::Line {
        let wanted: HashSet<_> = targets
            .iter()
            .copied()
            .filter(|cell| *cell != start)
            .collect();
        let stale: Vec<_> = runtime
            .grid_previews
            .keys()
            .copied()
            .filter(|cell| !wanted.contains(cell))
            .collect();
        for cell in stale {
            if let Some(preview) = runtime.grid_previews.remove(&cell) {
                let _ = world.remove_component_subtree(preview.preview_root_component_id);
            }
        }
    }

    let candidates: Vec<_> = match tool {
        GridGestureTool::Line => targets,
        GridGestureTool::FreeDraw | GridGestureTool::Spray => added,
    };
    for cell in candidates {
        if cell == start || runtime.grid_previews.contains_key(&cell) {
            continue;
        }
        let Some(point) = GridSystem::point_for_address(&grid, cell) else {
            continue;
        };
        if let Some(preview) = start_paint_preview_session(
            world,
            render_assets,
            emit,
            editor_root,
            renderable,
            point,
            context,
        ) {
            runtime.grid_previews.insert(cell, preview);
        }
    }
    Some(format!(
        "grid paint preview: {} cells",
        runtime.grid_previews.len() + 1
    ))
}

#[derive(Debug, Clone)]
struct PaintContext<'a> {
    asset: Option<&'a PaintAssetTemplate>,
    destination_editor: ComponentId,
    selected_color: [f32; 4],
    grid_system: GridSystem,
    /// User permission for snap-on-grid-hit. It never selects a grid by itself.
    snap_enabled: bool,
    /// Stable selected/active grid captured at gesture setup. This allows a
    /// hidden grid plane to control snapping without having to win the scene
    /// raycast against the object being painted.
    selected_grid: Option<CapturedGrid>,
}

impl<'a> PaintContext<'a> {
    fn grid_snap(
        &self,
        world: &World,
        target_renderable: ComponentId,
        hit_point: [f32; 3],
    ) -> Option<GridSnapResult> {
        let _ = (world, target_renderable);
        GridSystem::snap_cell_hit(&self.grid_for_snap()?, hit_point)
    }

    fn grid_for_snap(&self) -> Option<CapturedGrid> {
        self.snap_enabled.then_some(self.selected_grid).flatten()
    }
}

fn resolve_paint_context<'a>(
    world: &World,
    grid_system: &GridSystem,
    editor_root: ComponentId,
    panel_query_root: ComponentId,
    paint_state: &PaintState,
    editor_context: &EditorContextState,
    templates: &'a [PaintAssetTemplate],
) -> Option<PaintContext<'a>> {
    let start = Instant::now();
    let paint_panel_root = world.find_component(panel_query_root, PAINT_PANEL_ROOT_SELECTOR);
    let color_panel_root = world.find_component(panel_query_root, COLOR_PANEL_ROOT_SELECTOR);
    if !is_paint_active(
        paint_panel_root,
        color_panel_root,
        paint_state,
        editor_context,
    ) {
        paint_perf(
            "resolve_paint_context.inactive",
            start,
            format!(
                "tool={:?} panel={paint_panel_root:?}",
                paint_state.selected_tool
            ),
        );
        return None;
    }
    let destination_editor = match editor_context
        .last_scene_interacted_editor
        .or(Some(editor_root))
    {
        Some(editor) => editor,
        None => return None,
    };
    let asset = match paint_state.selected_tool {
        PaintTool::GridTool | PaintTool::Erase | PaintTool::Color => None,
        _ => {
            let selected_asset = paint_state.selected_asset.as_ref()?;
            let payload = selected_asset.component?;
            let asset_key =
                if let Some(data) = world.get_component_by_id_as::<DataComponent>(payload) {
                    match data.get("asset_key") {
                        Some(crate::engine::ecs::component::DataValue::Text(asset_key)) => {
                            asset_key.clone()
                        }
                        _ => return None,
                    }
                } else {
                    return None;
                };
            Some(
                templates
                    .iter()
                    .find(|template| template.key == asset_key)?,
            )
        }
    };
    let context = PaintContext {
        asset,
        destination_editor,
        selected_color: paint_state.selected_color.unwrap_or([1.0, 1.0, 1.0, 1.0]),
        grid_system: grid_system.clone(),
        snap_enabled: paint_state.snap_enabled,
        selected_grid: editor_context
            .active_grid_owner_transform
            .and_then(|owner| grid_system.active_grid_for_owner_transform(world, owner))
            .and_then(|active| grid_system.capture_grid(world, active))
            .or_else(|| grid_system.capture_active_grid_for_editor(world, destination_editor)),
    };
    paint_perf(
        "resolve_paint_context.active",
        start,
        format!(
            "tool={:?} asset_key={:?}",
            paint_state.selected_tool,
            asset.map(|asset| asset.key.as_str()),
        ),
    );
    Some(context)
}

struct PaintActivityStatus {
    active: bool,
    reason: String,
}

fn start_preview_session_for_tool(
    world: &mut World,
    render_assets: &mut crate::engine::graphics::RenderAssets,
    emit: &mut dyn SignalEmitter,
    editor_root: ComponentId,
    target_renderable: ComponentId,
    hit_point: [f32; 3],
    selected_tool: PaintTool,
    context: &PaintContext<'_>,
    editor_context: &EditorContextState,
) -> Option<PlacementPreviewSession> {
    match selected_tool {
        PaintTool::FreeDraw | PaintTool::Line | PaintTool::SprayCan
            if context.grid_for_snap().is_some() =>
        {
            start_paint_preview_session(
                world,
                render_assets,
                emit,
                editor_root,
                target_renderable,
                hit_point,
                context,
            )
        }
        PaintTool::GridTool => start_grid_preview_session(
            world,
            emit,
            editor_root,
            target_renderable,
            hit_point,
            context,
            editor_context,
        ),
        PaintTool::FreeDraw => start_paint_preview_session(
            world,
            render_assets,
            emit,
            editor_root,
            target_renderable,
            hit_point,
            context,
        ),
        _ => None,
    }
}

fn start_paint_preview_session(
    world: &mut World,
    render_assets: &mut crate::engine::graphics::RenderAssets,
    emit: &mut dyn SignalEmitter,
    editor_root: ComponentId,
    target_renderable: ComponentId,
    hit_point: [f32; 3],
    context: &PaintContext<'_>,
) -> Option<PlacementPreviewSession> {
    let asset = match context.asset {
        Some(asset) => asset,
        None => {
            if paint_stroke_debug_enabled() {
                eprintln!(
                    "paint_stroke_trace layer=paint phase=preview_start_failed stage=missing_asset"
                );
            }
            return None;
        }
    };
    let scene_parent = resolve_scene_parent(world, context.destination_editor);
    let asset_root = match spawn_asset_subtree(
        world,
        render_assets,
        emit,
        asset,
        context.selected_color,
    ) {
        Ok(asset_root) => asset_root,
        Err(error) => {
            if paint_stroke_debug_enabled() {
                eprintln!(
                    "paint_stroke_trace layer=paint phase=preview_start_failed stage=spawn_asset asset_key={:?} error={error}",
                    asset.key,
                );
            }
            return None;
        }
    };
    let preview_root =
        world.add_component_boxed_named("painted_asset_root", Box::new(TransformComponent::new()));
    let raycastable_root = world.add_component_boxed_named(
        "painted_asset_raycastable",
        Box::new(RaycastableComponent::enabled()),
    );
    let _ = world.add_child(raycastable_root, preview_root);
    let _ = world.add_child(preview_root, asset_root);
    let _ = world.add_child(scene_parent, raycastable_root);
    create_preview_shell(world, preview_root, emit, PlacementPreviewStyle::default());
    world.init_component_tree(raycastable_root, emit);
    let grid_snap = context.grid_snap(world, target_renderable, hit_point);
    let frame = match resolve_surface_placement_frame(
        world,
        target_renderable,
        hit_point,
        grid_snap,
    ) {
        Ok(frame) => frame,
        Err(error) => {
            if paint_stroke_debug_enabled() {
                eprintln!(
                    "paint_stroke_trace layer=paint phase=preview_start_failed stage=surface_frame asset_key={:?} error={error:?}",
                    asset.key,
                );
            }
            let _ = world.remove_component_subtree(raycastable_root);
            return None;
        }
    };
    let local_min_z = match asset_local_min_z(world, render_assets, preview_root) {
        Some(local_min_z) => local_min_z,
        None => {
            if paint_stroke_debug_enabled() {
                eprintln!(
                    "paint_stroke_trace layer=paint phase=preview_start_failed stage=asset_bounds asset_key={:?}",
                    asset.key,
                );
            }
            let _ = world.remove_component_subtree(raycastable_root);
            return None;
        }
    };
    let pose = match resolve_surface_aligned_pose_from_frame(&frame, local_min_z) {
        Ok(pose) => pose,
        Err(error) => {
            if paint_stroke_debug_enabled() {
                eprintln!(
                    "paint_stroke_trace layer=paint phase=preview_start_failed stage=placement_pose asset_key={:?} error={error:?}",
                    asset.key,
                );
            }
            let _ = world.remove_component_subtree(raycastable_root);
            return None;
        }
    };
    update_preview_pose(world, emit, preview_root, pose);
    Some(PlacementPreviewSession {
        active_editor: editor_root,
        placement_kind: PlacementKind::PaintAsset,
        preview_root_component_id: preview_root,
        target_renderable: Some(target_renderable),
        last_valid_placement_frame: Some(frame),
        grid_owner_transform: grid_snap.map(|snap| snap.grid_owner_transform),
        local_min_z,
    })
}

fn start_grid_preview_session(
    world: &mut World,
    emit: &mut dyn SignalEmitter,
    editor_root: ComponentId,
    target_renderable: ComponentId,
    hit_point: [f32; 3],
    context: &PaintContext<'_>,
    editor_context: &EditorContextState,
) -> Option<PlacementPreviewSession> {
    let grid_snap = context.grid_snap(world, target_renderable, hit_point);
    let frame =
        resolve_surface_placement_frame(world, target_renderable, hit_point, grid_snap).ok()?;
    let pose = resolve_surface_aligned_pose_from_frame(&frame, 0.0).ok()?;
    let mut preview_context = editor_context.clone();
    preview_context.cursor_translation = Some(pose.translation);
    preview_context.cursor_rotation = Some(remap_grid_rotation_to_surface_up(pose.rotation));
    let preview_root = GridSystem::new().spawn_grid_for_editor(
        world,
        emit,
        editor_root,
        GridSpawnSpec::from_cursor_pose(
            preview_context.cursor_translation,
            preview_context.cursor_rotation,
            true,
        ),
    );
    create_preview_shell(world, preview_root, emit, PlacementPreviewStyle::default());
    update_preview_pose(world, emit, preview_root, pose);
    Some(PlacementPreviewSession {
        active_editor: editor_root,
        placement_kind: PlacementKind::Grid,
        preview_root_component_id: preview_root,
        target_renderable: Some(target_renderable),
        last_valid_placement_frame: Some(frame),
        grid_owner_transform: grid_snap.map(|snap| snap.grid_owner_transform),
        local_min_z: 0.0,
    })
}

fn paint_activity_status(
    world: &World,
    grid_system: &GridSystem,
    active_editor: Option<ComponentId>,
    _panel_query_root: ComponentId,
    paint_state: &PaintState,
    editor_context: &EditorContextState,
) -> PaintActivityStatus {
    if editor_context.interaction_mode != EditorInteractionMode::Paint {
        return PaintActivityStatus {
            active: false,
            reason: "switch to Paint mode".to_string(),
        };
    }

    let asset_required = !matches!(
        paint_state.selected_tool,
        PaintTool::Erase | PaintTool::GridTool | PaintTool::Color
    );
    if asset_required
        && paint_state
            .selected_asset
            .as_ref()
            .and_then(|selection| selection.component)
            .is_none()
    {
        return PaintActivityStatus {
            active: false,
            reason: "no asset selected".to_string(),
        };
    }

    if matches!(paint_state.selected_tool, PaintTool::Line)
        && editor_context
            .active_grid_owner_transform
            .and_then(|owner| grid_system.active_grid_for_owner_transform(world, owner))
            .is_none()
        && active_editor
            .and_then(|editor| grid_system.active_grid_for_editor(world, editor))
            .is_none()
    {
        return PaintActivityStatus {
            active: false,
            reason: "Line requires a selected enabled grid".to_string(),
        };
    }

    match paint_state.selected_tool {
        PaintTool::FreeDraw
        | PaintTool::GridTool
        | PaintTool::Line
        | PaintTool::SprayCan
        | PaintTool::Color
        | PaintTool::Erase => {}
        _ => {
            return PaintActivityStatus {
                active: false,
                reason: format!("tool is not supported ({:?})", paint_state.selected_tool),
            };
        }
    }

    let Some(_editor_root) = active_editor else {
        return PaintActivityStatus {
            active: false,
            reason: "no active editor".to_string(),
        };
    };

    PaintActivityStatus {
        active: true,
        reason: "snap on shown grid hits only".to_string(),
    }
}

fn place_asset(
    world: &mut World,
    render_assets: &mut crate::engine::graphics::RenderAssets,
    emit: &mut dyn SignalEmitter,
    editor_root: ComponentId,
    target_renderable: ComponentId,
    hit_point: [f32; 3],
    asset: &PaintAssetTemplate,
    selected_color: [f32; 4],
    grid_snap: Option<GridSnapResult>,
) -> String {
    let scene_parent = resolve_scene_parent(world, editor_root);

    let asset_root = match spawn_asset_subtree(world, render_assets, emit, asset, selected_color) {
        Ok(asset_root) => asset_root,
        Err(error) => return error,
    };

    let Some(local_min_z) = asset_local_min_z(world, render_assets, asset_root) else {
        let _ = world.remove_component_subtree(asset_root);
        return "paint failed: asset bounds unavailable".to_string();
    };
    let frame =
        match resolve_surface_placement_frame(world, target_renderable, hit_point, grid_snap) {
            Ok(frame) => frame,
            Err(PlacementError::UnsupportedSurface) => {
                let _ = world.remove_component_subtree(asset_root);
                return "paint inactive: unsupported target surface".to_string();
            }
            Err(PlacementError::MissingTargetTransform) => {
                let _ = world.remove_component_subtree(asset_root);
                return "paint failed: target transform unavailable".to_string();
            }
            Err(PlacementError::MissingAssetBounds) => {
                unreachable!("surface frame cannot require asset bounds")
            }
        };
    let pose = match resolve_surface_aligned_pose_from_frame(&frame, local_min_z) {
        Ok(pose) => pose,
        Err(_) => {
            let _ = world.remove_component_subtree(asset_root);
            return "paint failed: placement pose unavailable".to_string();
        }
    };

    let raycastable_root = world.add_component_boxed_named(
        "painted_asset_raycastable",
        Box::new(RaycastableComponent::enabled()),
    );
    let wrapper = world.add_component_boxed_named(
        "painted_asset_root",
        Box::new(
            TransformComponent::new()
                .with_position(
                    pose.translation[0],
                    pose.translation[1],
                    pose.translation[2],
                )
                .with_rotation_quat(pose.rotation),
        ),
    );
    let _ = world.add_child(raycastable_root, wrapper);
    let _ = world.add_child(wrapper, asset_root);
    if let Some(snap) = grid_snap {
        GridSystem::bind_transform_to_grid(world, wrapper, snap.grid_owner_transform);
    }
    world.init_component_tree(raycastable_root, emit);
    emit.push_intent_now(
        raycastable_root,
        IntentValue::Attach {
            parent: scene_parent,
            child: raycastable_root,
        },
    );

    let grid_text = if grid_snap.is_some() {
        "snapped on grid hit"
    } else {
        "unsnapped"
    };
    format!("paint placed: {} | {}", asset.title, grid_text)
}

fn spawn_asset_subtree(
    world: &mut World,
    render_assets: &mut crate::engine::graphics::RenderAssets,
    emit: &mut dyn SignalEmitter,
    asset: &PaintAssetTemplate,
    selected_color: [f32; 4],
) -> Result<ComponentId, String> {
    let asset_root = module_calls::spawn_module_export(
        &asset.module_path.to_string_lossy(),
        &asset.export_name,
        &default_asset_args(asset, selected_color),
        world,
        emit,
        Some(render_assets),
        false,
    )
    .map_err(|error| format!("paint failed: asset spawn error: {error}"))?;
    sanitize_painted_asset_subtree(world, asset_root);
    apply_color_to_subtree(world, emit, asset_root, selected_color, true);
    Ok(asset_root)
}

fn asset_local_min_z(
    world: &World,
    render_assets: &crate::engine::graphics::RenderAssets,
    root: ComponentId,
) -> Option<f32> {
    match crate::engine::ecs::system::bounds_system::BoundsSystem::measure_renderable_subtree_bounds(
        world,
        render_assets,
        root,
    ) {
        crate::engine::ecs::system::bounds_system::RenderableBoundsMeasure::Measured(bounds) => {
            Some(bounds.min[2])
        }
        crate::engine::ecs::system::bounds_system::RenderableBoundsMeasure::Unmeasurable => None,
    }
}

fn sanitize_painted_asset_subtree(world: &mut World, root: ComponentId) {
    let mut stack = vec![root];
    let mut selection_components = Vec::new();
    let mut option_components = Vec::new();

    while let Some(node) = stack.pop() {
        if world
            .get_component_by_id_as::<SelectionComponent>(node)
            .is_some()
        {
            selection_components.push(node);
        }
        if world
            .get_component_by_id_as::<OptionComponent>(node)
            .is_some()
        {
            option_components.push(node);
        }
        for &child in world.children_of(node) {
            stack.push(child);
        }
    }

    for component in option_components {
        let _ = world.remove_component_leaf(component);
    }
    for component in selection_components {
        let _ = world.remove_component_leaf(component);
    }
}

fn default_asset_args(asset: &PaintAssetTemplate, selected_color: [f32; 4]) -> Vec<Value> {
    asset
        .param_names
        .iter()
        .map(|name| {
            let lower_name = name.to_lowercase();
            if lower_name.contains("color") {
                Value::Array(vec![
                    Value::Number(selected_color[0] as f64),
                    Value::Number(selected_color[1] as f64),
                    Value::Number(selected_color[2] as f64),
                    Value::Number(selected_color[3] as f64),
                ])
            } else if lower_name.contains("items") || lower_name.contains("sequence") {
                Value::Array(Vec::new())
            } else if lower_name.contains("path")
                || lower_name.contains("url")
                || lower_name.contains("uri")
            {
                Value::String("assets/world/default.mms".to_string())
            } else if lower_name.contains("title")
                || lower_name.contains("label")
                || lower_name.contains("name")
                || lower_name.contains("text")
            {
                Value::String("Paint".to_string())
            } else {
                Value::Null
            }
        })
        .collect()
}

fn update_paint_status(
    world: &mut World,
    emit: &mut dyn SignalEmitter,
    active_editor: Option<ComponentId>,
    panel_query_root: ComponentId,
    grid_system: &GridSystem,
    paint_state: &PaintState,
    editor_context: &EditorContextState,
    override_text: Option<String>,
) {
    let start = Instant::now();
    let Some(paint_panel_root) = world.find_component(panel_query_root, PAINT_PANEL_ROOT_SELECTOR)
    else {
        return;
    };
    let Some(status_wrap) = world.find_component(paint_panel_root, PAINT_STATUS_WRAP_SELECTOR)
    else {
        return;
    };
    let text = override_text.unwrap_or_else(|| {
        base_status_text(
            world,
            active_editor,
            panel_query_root,
            grid_system,
            paint_state,
            editor_context,
        )
    });
    paint_perf(
        "update_paint_status.compute_text",
        start,
        format!("active_editor={active_editor:?} text={text}"),
    );
    let set_start = Instant::now();
    set_status_text(world, emit, status_wrap, &text);
    paint_perf(
        "update_paint_status.set_text",
        set_start,
        format!("text={text}"),
    );
    paint_perf("update_paint_status.total", start, format!("text={text}"));
}

fn base_status_text(
    world: &World,
    active_editor: Option<ComponentId>,
    _panel_query_root: ComponentId,
    grid_system: &GridSystem,
    paint_state: &PaintState,
    editor_context: &EditorContextState,
) -> String {
    if editor_context.interaction_mode != EditorInteractionMode::Paint {
        return "paint inactive: switch to Paint mode".to_string();
    }

    let asset_required = !matches!(
        paint_state.selected_tool,
        PaintTool::Erase | PaintTool::GridTool | PaintTool::Color
    );
    if asset_required
        && paint_state
            .selected_asset
            .as_ref()
            .and_then(|selection| selection.component)
            .is_none()
    {
        return "paint inactive: no asset selected".to_string();
    }

    if matches!(paint_state.selected_tool, PaintTool::Line)
        && editor_context
            .active_grid_owner_transform
            .and_then(|owner| grid_system.active_grid_for_owner_transform(world, owner))
            .is_none()
        && active_editor
            .and_then(|editor| grid_system.active_grid_for_editor(world, editor))
            .is_none()
    {
        return "paint inactive: Line requires a selected enabled grid".to_string();
    }

    match paint_state.selected_tool {
        PaintTool::FreeDraw
        | PaintTool::GridTool
        | PaintTool::Line
        | PaintTool::SprayCan
        | PaintTool::Color
        | PaintTool::Erase => {}
        _ => {
            return format!(
                "paint inactive: tool is not supported ({:?})",
                paint_state.selected_tool
            );
        }
    }

    let Some(_editor_root) = active_editor else {
        return "paint inactive: no active editor".to_string();
    };

    let tool_name = match paint_state.selected_tool {
        PaintTool::FreeDraw => "Free Draw",
        PaintTool::GridTool => "Grid Tool",
        PaintTool::Line => "Line",
        PaintTool::SprayCan => "Spray Can",
        PaintTool::Color => "Color",
        PaintTool::Erase => "Erase",
        _ => unreachable!(),
    };

    let snap_status = if paint_state.snap_enabled {
        "snap: yes (selected/active grid)"
    } else {
        "snap: no"
    };
    format!("{tool_name} active | {snap_status}")
}

fn set_status_text(
    world: &mut World,
    emit: &mut dyn SignalEmitter,
    status_wrap: ComponentId,
    text: &str,
) {
    let Some(status_text) = world.find_component(status_wrap, PANEL_STATUS_VALUE_SELECTOR) else {
        return;
    };
    let Some(text_component) = world
        .get_component_by_id_as_mut::<crate::engine::ecs::component::TextComponent>(status_text)
    else {
        return;
    };
    if text_component.text == text {
        return;
    }
    text_component.text = text.to_string();
    text_component.mark_unbuilt();
    emit.push_intent_now(
        status_text,
        IntentValue::SetText {
            component_id: status_text,
            text: text.to_string(),
        },
    );
}

fn resolve_scene_parent(world: &World, editor_root: ComponentId) -> ComponentId {
    world
        .children_of(editor_root)
        .iter()
        .copied()
        .find(|&child| {
            world.component_label(child) != Some(RUNTIME_UI_ROOT_NAME)
                && world.component_label(child) != Some("editor_gizmo_anchor")
        })
        .unwrap_or(editor_root)
}

fn eligible_scene_hit(
    world: &World,
    editor_root: ComponentId,
    panel_query_root: ComponentId,
    renderable: ComponentId,
) -> bool {
    if nearest_editor_ancestor(world, renderable) != Some(editor_root) {
        return false;
    }
    if is_descendant_or_self(world, panel_query_root, renderable) {
        return false;
    }
    if has_selectable_off_ancestor(world, renderable) {
        return false;
    }
    if has_transform_gizmo_ancestor(world, renderable) {
        return false;
    }
    true
}

fn nearest_editor_ancestor(world: &World, start: ComponentId) -> Option<ComponentId> {
    let mut cur = Some(start);
    while let Some(node) = cur {
        if world
            .get_component_by_id_as::<EditorComponent>(node)
            .is_some()
        {
            return Some(node);
        }
        cur = world.parent_of(node);
    }
    None
}

fn has_selectable_off_ancestor(world: &World, start: ComponentId) -> bool {
    let mut cur = Some(start);
    while let Some(node) = cur {
        if world
            .get_component_by_id_as::<SelectableComponent>(node)
            .map(|selectable| !selectable.enabled)
            .unwrap_or(false)
        {
            return true;
        }
        cur = world.parent_of(node);
    }
    false
}

fn has_transform_gizmo_ancestor(world: &World, start: ComponentId) -> bool {
    let mut cur = Some(start);
    while let Some(node) = cur {
        if world
            .get_component_by_id_as::<TransformGizmoComponent>(node)
            .is_some()
        {
            return true;
        }
        cur = world.parent_of(node);
    }
    false
}

fn is_descendant_or_self(world: &World, ancestor: ComponentId, node: ComponentId) -> bool {
    let mut current = Some(node);
    while let Some(component) = current {
        if component == ancestor {
            return true;
        }
        current = world.parent_of(component);
    }
    false
}

fn update_last_scene_interacted_editor(
    world: &World,
    editor_context_state: &Arc<Mutex<EditorContextState>>,
    event: &PaintEvent,
) {
    let renderable = match event {
        PaintEvent::SceneClick { renderable, .. }
        | PaintEvent::StrokeStarted { renderable, .. }
        | PaintEvent::StrokeMoved { renderable, .. } => *renderable,
        _ => return,
    };
    let Some(hit) =
        crate::engine::ecs::system::editor_scene_hit::resolve_world_scene_hit(world, renderable)
    else {
        return;
    };
    let Some(editor_root) = hit.editor_root else {
        return;
    };
    if let Ok(mut guard) = editor_context_state.lock() {
        guard.last_scene_interacted_editor = Some(editor_root);
    }
}

fn apply_color_to_subtree(
    world: &mut World,
    emit: &mut dyn SignalEmitter,
    root: ComponentId,
    rgba: [f32; 4],
    attach_if_missing: bool,
) -> bool {
    let mut stack = vec![root];
    let mut found_color = false;
    let mut first_renderable = None;
    while let Some(node) = stack.pop() {
        if world
            .get_component_by_id_as::<crate::engine::ecs::component::RenderableComponent>(node)
            .is_some()
            && first_renderable.is_none()
        {
            first_renderable = Some(node);
        }
        if let Some(color) =
            world.get_component_by_id_as_mut::<crate::engine::ecs::component::ColorComponent>(node)
        {
            color.rgba = rgba;
            found_color = true;
            emit.push_intent_now(node, IntentValue::RegisterColor { component_id: node });
        }
        for &child in world.children_of(node) {
            stack.push(child);
        }
    }
    if !found_color && attach_if_missing {
        if let Some(parent) = first_renderable.or(Some(root)) {
            let color = world.add_component(crate::engine::ecs::component::ColorComponent::rgba(
                rgba[0], rgba[1], rgba[2], rgba[3],
            ));
            let _ = world.add_child(parent, color);
            return true;
        }
    }
    found_color
}

/// Apply an explicit tint to exactly one raycast-hit renderable.
///
/// Immediate color children are renderable-local overrides. Creating one when
/// absent intentionally shadows any inherited color without affecting sibling
/// primitives in the same object.
fn apply_color_to_renderable(
    world: &mut World,
    emit: &mut dyn SignalEmitter,
    renderable: ComponentId,
    rgba: [f32; 4],
) -> bool {
    if world
        .get_component_by_id_as::<crate::engine::ecs::component::RenderableComponent>(renderable)
        .is_none()
    {
        return false;
    }

    let immediate_color = world.children_of(renderable).iter().copied().find(|child| {
        world
            .get_component_by_id_as::<crate::engine::ecs::component::ColorComponent>(*child)
            .is_some()
    });

    let color = if let Some(color) = immediate_color {
        world
            .get_component_by_id_as_mut::<crate::engine::ecs::component::ColorComponent>(color)
            .expect("immediate Color component disappeared")
            .rgba = rgba;
        color
    } else {
        let color = world.add_component(crate::engine::ecs::component::ColorComponent::rgba(
            rgba[0], rgba[1], rgba[2], rgba[3],
        ));
        if world.add_child(renderable, color).is_err() {
            return false;
        }
        color
    };

    emit.push_intent_now(
        color,
        IntentValue::RegisterColor {
            component_id: color,
        },
    );
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::ecs::command_queue::CommandQueue;
    use crate::engine::ecs::component::{ColorComponent, GridComponent, RenderableComponent};
    use crate::engine::ecs::system::SystemWorld;
    use crate::engine::graphics::primitives::{MeshHandle, TextureHandle};
    use crate::engine::graphics::{
        CpuMesh, MeshUploader, RenderAssets, TextureUploader, VisualWorld,
    };
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[derive(Default)]
    struct TestUploader {
        next_mesh: u32,
        next_texture: u32,
    }

    impl MeshUploader for TestUploader {
        fn upload_mesh(
            &mut self,
            _mesh: &CpuMesh,
        ) -> Result<MeshHandle, Box<dyn std::error::Error>> {
            let handle = MeshHandle(self.next_mesh);
            self.next_mesh += 1;
            Ok(handle)
        }
    }

    #[test]
    fn committed_grid_snapped_paint_preview_binds_its_manipulation_wrapper() {
        let mut world = World::default();
        let editor = world.add_component(EditorComponent::new());
        let grid_owner = world.add_component(TransformComponent::new());
        let grid = world.add_component(GridComponent::new(0.5));
        let wrapper = world.add_component(TransformComponent::new());
        world.add_child(editor, grid_owner).unwrap();
        world.add_child(grid_owner, grid).unwrap();
        world.add_child(editor, wrapper).unwrap();
        let session = PlacementPreviewSession {
            active_editor: editor,
            placement_kind: PlacementKind::PaintAsset,
            preview_root_component_id: wrapper,
            target_renderable: None,
            last_valid_placement_frame: None,
            grid_owner_transform: Some(grid_owner),
            local_min_z: 0.0,
        };

        assert!(retain_paint_preview_grid_binding(&mut world, &session));
        assert_eq!(
            GridSystem::bound_grid_transform(&world, wrapper),
            Some(grid_owner)
        );
    }

    #[test]
    fn paint_debug_marker_is_noninteractive_nonserializable_and_movable() {
        let mut world = World::default();
        let mut emit = CommandQueue::new();
        let marker = spawn_paint_debug_marker(
            &mut world,
            &mut emit,
            "paint_debug_test_marker",
            [1.0, 2.0, 3.0],
            [0.1, 0.9, 1.0, 1.0],
            0.1,
        );

        let mut stack = vec![marker];
        let mut selectable_off = false;
        let mut serialize_off = false;
        let mut raycastable_off = false;
        while let Some(node) = stack.pop() {
            selectable_off |= world
                .get_component_by_id_as::<SelectableComponent>(node)
                .is_some_and(|component| !component.enabled);
            serialize_off |= world
                .get_component_by_id_as::<SerializeComponent>(node)
                .is_some_and(|component| !component.enabled);
            raycastable_off |= world
                .get_component_by_id_as::<RaycastableComponent>(node)
                .is_some_and(|component| !component.enable);
            stack.extend(world.children_of(node));
        }
        assert!(selectable_off);
        assert!(serialize_off);
        assert!(raycastable_off);

        update_paint_debug_marker(&mut world, &mut emit, marker, [4.0, 5.0, 6.0]);
        assert_eq!(
            world
                .get_component_by_id_as::<TransformComponent>(marker)
                .expect("marker transform")
                .transform
                .translation,
            [4.0, 5.0, 6.0],
        );
    }

    /// Evaluates an example scene with the crate evaluator into a fresh world.
    fn eval_example(path: &str) -> crate::scripting::runner::EvalOutput {
        let source = std::fs::read_to_string(path).unwrap();
        let mut world = World::default();
        let mut rx = crate::engine::ecs::RxWorld::default();
        let mut queue = crate::engine::ecs::CommandQueue::new();
        crate::scripting::runner::eval_with_runtime_spec_at_path(
            &source, Some(path), &mut world, &mut rx, None, &mut queue,
        )
    }

    #[test]
    fn paint_stroke_debug_example_evaluates() {
        let output = eval_example("examples/paint-stroke-debug.mms");
        assert!(output.errors.is_empty(), "{:?}", output.errors);
    }

    #[test]
    fn paint_grids_desktop_example_evaluates() {
        let output = eval_example("examples/paint-grids-desktop.mms");
        assert!(output.errors.is_empty(), "{:?}", output.errors);
    }

    impl TextureUploader for TestUploader {
        fn upload_texture_rgba8(
            &mut self,
            _rgba: &[u8],
            _width: u32,
            _height: u32,
        ) -> Result<TextureHandle, Box<dyn std::error::Error>> {
            let handle = TextureHandle(self.next_texture);
            self.next_texture += 1;
            Ok(handle)
        }

        fn upload_texture_bc7(
            &mut self,
            _bc7_blocks: &[u8],
            _width: u32,
            _height: u32,
            _srgb: bool,
        ) -> Result<TextureHandle, Box<dyn std::error::Error>> {
            let handle = TextureHandle(self.next_texture);
            self.next_texture += 1;
            Ok(handle)
        }
    }

    fn visual_color(world: &World, visuals: &VisualWorld, renderable: ComponentId) -> [f32; 4] {
        let handle = world
            .get_component_by_id_as::<RenderableComponent>(renderable)
            .and_then(RenderableComponent::get_handle)
            .expect("registered renderable handle");
        visuals.instance(handle).expect("visual instance").color
    }

    #[test]
    fn color_updates_only_the_hit_renderable_and_visible_registration() {
        let mut world = World::default();
        let mut emit = CommandQueue::new();
        let mut visuals = VisualWorld::default();
        let mut systems = SystemWorld::default();
        let mut render_assets = RenderAssets::new();
        let mut uploader = TestUploader::default();

        let root = world.add_component(TransformComponent::new());
        let hit = world.add_component(RenderableComponent::cube());
        let hit_color = world.add_component(ColorComponent::rgba(0.8, 0.7, 0.6, 1.0));
        let sibling = world.add_component(RenderableComponent::cube());
        let sibling_color = world.add_component(ColorComponent::rgba(0.3, 0.4, 0.5, 1.0));
        world.add_child(root, hit).unwrap();
        world.add_child(hit, hit_color).unwrap();
        world.add_child(root, sibling).unwrap();
        world.add_child(sibling, sibling_color).unwrap();
        world.init_component_tree(root, &mut emit);
        systems.process_commands(&mut world, &mut visuals, &mut render_assets, &mut emit);
        systems.prepare_render(
            &mut world,
            &mut visuals,
            &mut render_assets,
            &mut uploader,
            &mut emit,
        );

        assert!(apply_color_to_renderable(
            &mut world,
            &mut emit,
            hit,
            [0.1, 0.2, 0.9, 1.0],
        ));
        systems.process_commands(&mut world, &mut visuals, &mut render_assets, &mut emit);
        systems.prepare_render(
            &mut world,
            &mut visuals,
            &mut render_assets,
            &mut uploader,
            &mut emit,
        );

        assert_eq!(
            world
                .get_component_by_id_as::<ColorComponent>(hit_color)
                .unwrap()
                .rgba,
            [0.1, 0.2, 0.9, 1.0]
        );
        assert_eq!(
            world
                .get_component_by_id_as::<ColorComponent>(sibling_color)
                .unwrap()
                .rgba,
            [0.3, 0.4, 0.5, 1.0]
        );
        assert_eq!(visual_color(&world, &visuals, hit), [0.1, 0.2, 0.9, 1.0]);
        assert_eq!(
            visual_color(&world, &visuals, sibling),
            [0.3, 0.4, 0.5, 1.0]
        );
    }

    #[test]
    fn color_attaches_and_registers_renderable_local_tint_when_missing() {
        let mut world = World::default();
        let mut emit = CommandQueue::new();
        let mut visuals = VisualWorld::default();
        let mut systems = SystemWorld::default();
        let mut render_assets = RenderAssets::new();
        let mut uploader = TestUploader::default();

        let root = world.add_component(TransformComponent::new());
        let inherited_color = world.add_component(ColorComponent::rgba(0.8, 0.7, 0.6, 1.0));
        let hit = world.add_component(RenderableComponent::cube());
        world.add_child(root, inherited_color).unwrap();
        world.add_child(inherited_color, hit).unwrap();
        world.init_component_tree(root, &mut emit);
        systems.process_commands(&mut world, &mut visuals, &mut render_assets, &mut emit);
        systems.prepare_render(
            &mut world,
            &mut visuals,
            &mut render_assets,
            &mut uploader,
            &mut emit,
        );

        assert!(apply_color_to_renderable(
            &mut world,
            &mut emit,
            hit,
            [0.9, 0.2, 0.1, 1.0],
        ));
        systems.process_commands(&mut world, &mut visuals, &mut render_assets, &mut emit);
        systems.prepare_render(
            &mut world,
            &mut visuals,
            &mut render_assets,
            &mut uploader,
            &mut emit,
        );

        let local_color = world
            .children_of(hit)
            .iter()
            .copied()
            .find(|child| {
                world
                    .get_component_by_id_as::<ColorComponent>(*child)
                    .is_some()
            })
            .expect("renderable-local Color component");
        assert_eq!(
            world
                .get_component_by_id_as::<ColorComponent>(local_color)
                .unwrap()
                .rgba,
            [0.9, 0.2, 0.1, 1.0]
        );
        assert_eq!(visual_color(&world, &visuals, hit), [0.9, 0.2, 0.1, 1.0]);
    }

    fn temp_asset_directory() -> PathBuf {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("time went backwards")
            .as_nanos();
        let tmp_dir = std::env::temp_dir().join(format!("mittens_engine_paint_assets_{}", now));
        std::fs::create_dir_all(&tmp_dir).expect("create temp dir");
        tmp_dir
    }

    fn write_test_asset(dir: &std::path::Path) {
        std::fs::write(
            dir.join("paint_asset.mms"),
            r#"
                export fn heart_stamp() {
                    return T {
                        T.scale(0.2, 0.2, 0.2) {
                            C.rgba(1.0, 0.2, 0.2, 1.0) {
                                Renderable.heart(32)
                            }
                        }
                    }
                }
            "#,
        )
        .expect("write asset");
    }

    fn find_named_root(world: &World, name: &str) -> ComponentId {
        world
            .all_components()
            .find(|&component_id| {
                world.parent_of(component_id).is_none()
                    && world.component_label(component_id) == Some(name)
            })
            .expect("named root")
    }

    fn push_click(systems: &mut SystemWorld, renderable: ComponentId) {
        systems.rx.push_event(
            renderable,
            EventSignal::Click {
                raycaster: renderable,
                renderable,
                hit_point: [0.0, 0.0, 0.5],
                screen_pos_px: None,
            },
        );
    }

    fn push_drag_place(systems: &mut SystemWorld, renderable: ComponentId) {
        systems.rx.push_event(
            renderable,
            EventSignal::DragStart {
                activation_source: crate::engine::ecs::PointerActivationSource::Trigger,
                raycaster: renderable,
                renderable,
                hit_point: [0.0, 0.0, 0.5],
                ray_dir_world: [0.0, 0.0, -1.0],
                screen_pos_px: None,
            },
        );
        systems.rx.push_event(
            renderable,
            EventSignal::DragMove {
                activation_source: crate::engine::ecs::PointerActivationSource::Trigger,
                raycaster: renderable,
                renderable,
                hit_point: [0.2, 0.0, 0.5],
                delta_world: [0.2, 0.0, 0.0],
                screen_pos_px: None,
                screen_delta_px: None,
            },
        );
        systems.rx.push_event(
            renderable,
            EventSignal::DragEnd {
                activation_source: crate::engine::ecs::PointerActivationSource::Trigger,
                raycaster: renderable,
                renderable,
                hit_point: Some([0.2, 0.0, 0.5]),
            },
        );
    }

    fn count_named_descendants(world: &World, root: ComponentId, name: &str) -> usize {
        let mut count = 0;
        let mut stack = vec![root];
        while let Some(node) = stack.pop() {
            if world.component_label(node) == Some(name) {
                count += 1;
            }
            for &child in world.children_of(node) {
                stack.push(child);
            }
        }
        count
    }

    fn push_asset_and_panel_focus(
        world: &World,
        systems: &mut SystemWorld,
        paint_panel_root: ComponentId,
    ) {
        let asset_item = world
            .find_component(
                find_named_root(world, RUNTIME_UI_ROOT_NAME),
                "[name='asset_item']",
            )
            .expect("asset item");
        systems.rx.push_event(
            asset_item,
            EventSignal::Click {
                raycaster: asset_item,
                renderable: asset_item,
                hit_point: [0.0, 0.0, 0.0],
                screen_pos_px: None,
            },
        );
        systems.rx.push_event(
            paint_panel_root,
            EventSignal::Click {
                raycaster: paint_panel_root,
                renderable: paint_panel_root,
                hit_point: [0.0, 0.0, 0.0],
                screen_pos_px: None,
            },
        );
    }

    fn init_editor_fixture() -> (
        World,
        CommandQueue,
        VisualWorld,
        SystemWorld,
        RenderAssets,
        ComponentId,
        ComponentId,
        ComponentId,
        ComponentId,
    ) {
        let tmp_dir = temp_asset_directory();
        write_test_asset(&tmp_dir);

        let mut world = World::default();
        let mut emit = CommandQueue::new();
        let mut visuals = VisualWorld::default();
        let mut systems = SystemWorld::default();
        let mut render_assets = RenderAssets::new();

        systems
            .asset_system
            .scan_assets_dir(&tmp_dir)
            .expect("scan");
        systems.selection.install_handlers(&mut systems.rx);

        let editor_root =
            world.add_component_boxed_named("editor_root", Box::new(EditorComponent::new()));
        let scene_root =
            world.add_component_boxed_named("scene_root", Box::new(TransformComponent::new()));
        let target = world.add_component_boxed_named("target", Box::new(TransformComponent::new()));
        let color = world.add_component(ColorComponent::rgba(0.7, 0.7, 0.7, 1.0));
        let renderable = world.add_component(RenderableComponent::cube());
        let _ = world.add_child(editor_root, scene_root);
        let _ = world.add_child(scene_root, target);
        let _ = world.add_child(target, color);
        let _ = world.add_child(color, renderable);

        world.init_component_tree(editor_root, &mut emit);
        systems.process_commands(&mut world, &mut visuals, &mut render_assets, &mut emit);

        let runtime_ui_root = find_named_root(&world, RUNTIME_UI_ROOT_NAME);
        let paint_panel_root = world
            .find_component(runtime_ui_root, PAINT_PANEL_ROOT_SELECTOR)
            .expect("paint panel");

        push_asset_and_panel_focus(&world, &mut systems, paint_panel_root);
        let _ = systems.process_signals(
            &mut world,
            &mut visuals,
            &mut render_assets,
            &mut emit,
            100_000,
        );
        systems.rx.begin_frame();
        let _ = systems.process_signals(
            &mut world,
            &mut visuals,
            &mut render_assets,
            &mut emit,
            100_000,
        );
        systems.rx.begin_frame();
        let _ = systems.process_signals(
            &mut world,
            &mut visuals,
            &mut render_assets,
            &mut emit,
            100_000,
        );
        systems.rx.push_event(
            paint_panel_root,
            EventSignal::Click {
                raycaster: paint_panel_root,
                renderable: paint_panel_root,
                hit_point: [0.0, 0.0, 0.0],
                screen_pos_px: None,
            },
        );
        let _ = systems.process_signals(
            &mut world,
            &mut visuals,
            &mut render_assets,
            &mut emit,
            100_000,
        );
        systems.rx.begin_frame();
        let _ = systems.process_signals(
            &mut world,
            &mut visuals,
            &mut render_assets,
            &mut emit,
            100_000,
        );

        (
            world,
            emit,
            visuals,
            systems,
            render_assets,
            editor_root,
            scene_root,
            renderable,
            paint_panel_root,
        )
    }

    #[test]
    fn paint_inactive_without_asset_selection() {
        let mut world = World::default();
        let mut emit = CommandQueue::new();
        let mut visuals = VisualWorld::default();
        let mut systems = SystemWorld::default();
        let mut render_assets = RenderAssets::new();

        let editor_root =
            world.add_component_boxed_named("editor_root", Box::new(EditorComponent::new()));
        let scene_root =
            world.add_component_boxed_named("scene_root", Box::new(TransformComponent::new()));
        let target = world.add_component_boxed_named("target", Box::new(TransformComponent::new()));
        let color = world.add_component(ColorComponent::rgba(1.0, 1.0, 1.0, 1.0));
        let renderable = world.add_component(RenderableComponent::cube());
        let _ = world.add_child(editor_root, scene_root);
        let _ = world.add_child(scene_root, target);
        let _ = world.add_child(target, color);
        let _ = world.add_child(color, renderable);

        world.init_component_tree(editor_root, &mut emit);
        systems.process_commands(&mut world, &mut visuals, &mut render_assets, &mut emit);

        push_drag_place(&mut systems, renderable);
        let _ = systems.process_signals(
            &mut world,
            &mut visuals,
            &mut render_assets,
            &mut emit,
            100_000,
        );
        systems.process_commands(&mut world, &mut visuals, &mut render_assets, &mut emit);

        assert_eq!(
            count_named_descendants(&world, editor_root, "painted_asset_root"),
            0
        );
    }

    #[test]
    fn asset_selection_bootstraps_to_data_payload() {
        let (
            world,
            _emit,
            _visuals,
            _systems,
            _render_assets,
            _editor_root,
            _scene_root,
            _renderable,
            _paint_panel_root,
        ) = init_editor_fixture();

        let payload = _systems
            .editor_context
            .shared_state()
            .lock()
            .expect("editor context state")
            .selected_asset_payload
            .expect("selected payload");
        let asset_payload = world
            .get_component_by_id_as::<DataComponent>(payload)
            .expect("asset payload data");

        assert!(matches!(
            asset_payload.get("asset_key"),
            Some(DataValue::Text(asset_key)) if !asset_key.is_empty()
        ));
    }

    #[test]
    fn palette_selection_updates_active_well_without_recoloring_swatches() {
        let (
            mut world,
            mut emit,
            mut visuals,
            mut systems,
            mut render_assets,
            _editor_root,
            _scene_root,
            _renderable,
            _paint_panel_root,
        ) = init_editor_fixture();
        let runtime_ui_root = find_named_root(&world, RUNTIME_UI_ROOT_NAME);
        assert_eq!(
            world
                .find_all_components(runtime_ui_root, "[name='color_swatch_payload']")
                .len(),
            16
        );
        let well = world
            .find_component(runtime_ui_root, ACTIVE_COLOR_WELL_SELECTOR)
            .expect("active color well");
        let well_style = world
            .children_of(well)
            .iter()
            .copied()
            .find(|&child| {
                world
                    .get_component_by_id_as::<StyleComponent>(child)
                    .is_some()
            })
            .expect("active color well style");
        assert_eq!(
            world
                .get_component_by_id_as::<StyleComponent>(well_style)
                .expect("well style")
                .background_color,
            Some([1.0, 1.0, 1.0, 1.0])
        );

        for (name, expected) in [
            ("swatch_0", [1.0, 0.0, 0.0, 1.0]),
            ("swatch_2", [0.0, 0.0, 1.0, 1.0]),
        ] {
            let swatch = world
                .find_component(runtime_ui_root, &format!("#{name}"))
                .unwrap_or_else(|| panic!("{name}"));
            let swatch_style = world
                .children_of(swatch)
                .iter()
                .copied()
                .find(|&child| {
                    world
                        .get_component_by_id_as::<StyleComponent>(child)
                        .is_some()
                })
                .expect("swatch style");
            systems.rx.push_event(
                swatch,
                EventSignal::Click {
                    raycaster: swatch,
                    renderable: swatch,
                    hit_point: [0.0, 0.0, 0.0],
                    screen_pos_px: None,
                },
            );
            let _ = systems.process_signals(
                &mut world,
                &mut visuals,
                &mut render_assets,
                &mut emit,
                100_000,
            );
            systems.rx.begin_frame();
            let _ = systems.process_signals(
                &mut world,
                &mut visuals,
                &mut render_assets,
                &mut emit,
                100_000,
            );
            assert_eq!(
                world
                    .get_component_by_id_as::<StyleComponent>(well_style)
                    .expect("well style")
                    .background_color,
                Some(expected)
            );
            assert_eq!(
                world
                    .get_component_by_id_as::<StyleComponent>(swatch_style)
                    .expect("swatch style")
                    .background_color,
                Some(expected)
            );
        }

        let selection_root = world
            .find_component(runtime_ui_root, COLOR_PANEL_SELECTION_SELECTOR)
            .expect("palette selection");
        assert!(
            !world
                .get_component_by_id_as::<SelectionComponent>(selection_root)
                .expect("palette selection")
                .visual_feedback
        );
        assert_eq!(
            systems
                .editor_paint
                .shared_state
                .lock()
                .expect("paint state")
                .selected_color,
            Some([0.0, 0.0, 1.0, 1.0])
        );
    }

    #[test]
    fn paint_places_when_focused_and_asset_selected() {
        let (
            mut world,
            mut emit,
            mut visuals,
            mut systems,
            mut render_assets,
            editor_root,
            _scene_root,
            renderable,
            _paint_panel_root,
        ) = init_editor_fixture();

        push_drag_place(&mut systems, renderable);
        let _ = systems.process_signals(
            &mut world,
            &mut visuals,
            &mut render_assets,
            &mut emit,
            100_000,
        );
        systems.process_commands(&mut world, &mut visuals, &mut render_assets, &mut emit);

        assert_eq!(
            count_named_descendants(&world, editor_root, "painted_asset_root"),
            1
        );
    }

    #[test]
    fn painted_assets_get_raycastable_ancestor() {
        let (
            mut world,
            mut emit,
            mut visuals,
            mut systems,
            mut render_assets,
            editor_root,
            _scene_root,
            renderable,
            _paint_panel_root,
        ) = init_editor_fixture();

        push_drag_place(&mut systems, renderable);
        let _ = systems.process_signals(
            &mut world,
            &mut visuals,
            &mut render_assets,
            &mut emit,
            100_000,
        );
        systems.process_commands(&mut world, &mut visuals, &mut render_assets, &mut emit);

        let painted_root = world
            .find_component(editor_root, "[name='painted_asset_root']")
            .expect("painted asset root");
        let painted_renderable = world
            .find_component(painted_root, "Renderable")
            .expect("painted renderable");

        assert!(
            crate::engine::ecs::system::BvhSystem::renderable_is_raycastable(
                &world,
                painted_renderable
            ),
            "expected painted asset renderables to inherit a raycastable ancestor"
        );
    }

    #[test]
    fn non_grid_drag_places_once_per_gesture() {
        let (
            mut world,
            mut emit,
            mut visuals,
            mut systems,
            mut render_assets,
            editor_root,
            _scene_root,
            renderable,
            _paint_panel_root,
        ) = init_editor_fixture();

        systems.rx.push_event(
            renderable,
            EventSignal::DragStart {
                activation_source: crate::engine::ecs::PointerActivationSource::Trigger,
                raycaster: renderable,
                renderable,
                hit_point: [0.0, 0.0, 0.5],
                ray_dir_world: [0.0, 0.0, -1.0],
                screen_pos_px: None,
            },
        );
        systems.rx.push_event(
            renderable,
            EventSignal::DragMove {
                activation_source: crate::engine::ecs::PointerActivationSource::Trigger,
                raycaster: renderable,
                renderable,
                hit_point: [0.1, 0.0, 0.5],
                delta_world: [0.1, 0.0, 0.0],
                screen_pos_px: None,
                screen_delta_px: None,
            },
        );
        systems.rx.push_event(
            renderable,
            EventSignal::DragMove {
                activation_source: crate::engine::ecs::PointerActivationSource::Trigger,
                raycaster: renderable,
                renderable,
                hit_point: [0.2, 0.0, 0.5],
                delta_world: [0.1, 0.0, 0.0],
                screen_pos_px: None,
                screen_delta_px: None,
            },
        );
        systems.rx.push_event(
            renderable,
            EventSignal::DragEnd {
                activation_source: crate::engine::ecs::PointerActivationSource::Trigger,
                raycaster: renderable,
                renderable,
                hit_point: Some([0.2, 0.0, 0.5]),
            },
        );
        let _ = systems.process_signals(
            &mut world,
            &mut visuals,
            &mut render_assets,
            &mut emit,
            100_000,
        );
        systems.process_commands(&mut world, &mut visuals, &mut render_assets, &mut emit);

        assert_eq!(
            count_named_descendants(&world, editor_root, "painted_asset_root"),
            1
        );
    }

    #[test]
    fn grid_drag_keeps_painting_scoped_to_one_editor() {
        let (
            mut world,
            mut emit,
            mut visuals,
            mut systems,
            mut render_assets,
            editor_root,
            scene_root,
            renderable,
            _paint_panel_root,
        ) = init_editor_fixture();

        let grid = world.add_component_boxed_named("grid", Box::new(GridComponent::new(0.5)));
        let _ = world.add_child(scene_root, grid);
        world.init_component_tree(grid, &mut emit);
        world
            .get_component_by_id_as_mut::<EditorComponent>(editor_root)
            .expect("editor")
            .selected = Some(grid);

        systems.rx.push_event(
            renderable,
            EventSignal::DragStart {
                activation_source: crate::engine::ecs::PointerActivationSource::Trigger,
                raycaster: renderable,
                renderable,
                hit_point: [0.0, 0.0, 0.5],
                ray_dir_world: [0.0, 0.0, -1.0],
                screen_pos_px: None,
            },
        );
        systems.rx.push_event(
            renderable,
            EventSignal::DragMove {
                activation_source: crate::engine::ecs::PointerActivationSource::Trigger,
                raycaster: renderable,
                renderable,
                hit_point: [0.1, 0.1, 0.5],
                delta_world: [0.1, 0.1, 0.0],
                screen_pos_px: None,
                screen_delta_px: None,
            },
        );
        systems.rx.push_event(
            renderable,
            EventSignal::DragMove {
                activation_source: crate::engine::ecs::PointerActivationSource::Trigger,
                raycaster: renderable,
                renderable,
                hit_point: [0.15, 0.1, 0.5],
                delta_world: [0.05, 0.0, 0.0],
                screen_pos_px: None,
                screen_delta_px: None,
            },
        );
        systems.rx.push_event(
            renderable,
            EventSignal::DragMove {
                activation_source: crate::engine::ecs::PointerActivationSource::Trigger,
                raycaster: renderable,
                renderable,
                hit_point: [0.6, 0.1, 0.5],
                delta_world: [0.45, 0.0, 0.0],
                screen_pos_px: None,
                screen_delta_px: None,
            },
        );
        systems.rx.push_event(
            renderable,
            EventSignal::DragEnd {
                activation_source: crate::engine::ecs::PointerActivationSource::Trigger,
                raycaster: renderable,
                renderable,
                hit_point: Some([0.6, 0.1, 0.5]),
            },
        );
        let _ = systems.process_signals(
            &mut world,
            &mut visuals,
            &mut render_assets,
            &mut emit,
            100_000,
        );
        systems.process_commands(&mut world, &mut visuals, &mut render_assets, &mut emit);

        assert_eq!(
            count_named_descendants(&world, editor_root, "painted_asset_root"),
            2,
            "the drag crosses two grid cells and each must be committed once"
        );
    }

    #[test]
    fn shared_ui_state_routes_paint_to_latest_scene_interaction_editor() {
        let tmp_dir = temp_asset_directory();
        write_test_asset(&tmp_dir);

        let mut world = World::default();
        let mut emit = CommandQueue::new();
        let mut visuals = VisualWorld::default();
        let mut systems = SystemWorld::default();
        let mut render_assets = RenderAssets::new();

        systems
            .asset_system
            .scan_assets_dir(&tmp_dir)
            .expect("scan");
        systems.selection.install_handlers(&mut systems.rx);

        let editor_a =
            world.add_component_boxed_named("editor_a", Box::new(EditorComponent::new()));
        let scene_a =
            world.add_component_boxed_named("scene_a", Box::new(TransformComponent::new()));
        let target_a =
            world.add_component_boxed_named("target_a", Box::new(TransformComponent::new()));
        let color_a = world.add_component(ColorComponent::rgba(0.7, 0.7, 0.7, 1.0));
        let renderable_a = world.add_component(RenderableComponent::cube());
        let _ = world.add_child(editor_a, scene_a);
        let _ = world.add_child(scene_a, target_a);
        let _ = world.add_child(target_a, color_a);
        let _ = world.add_child(color_a, renderable_a);

        let editor_b =
            world.add_component_boxed_named("editor_b", Box::new(EditorComponent::new()));
        let scene_b =
            world.add_component_boxed_named("scene_b", Box::new(TransformComponent::new()));
        let target_b =
            world.add_component_boxed_named("target_b", Box::new(TransformComponent::new()));
        let color_b = world.add_component(ColorComponent::rgba(0.7, 0.7, 0.7, 1.0));
        let renderable_b = world.add_component(RenderableComponent::cube());
        let _ = world.add_child(editor_b, scene_b);
        let _ = world.add_child(scene_b, target_b);
        let _ = world.add_child(target_b, color_b);
        let _ = world.add_child(color_b, renderable_b);

        world.init_component_tree(editor_a, &mut emit);
        world.init_component_tree(editor_b, &mut emit);
        systems.process_commands(&mut world, &mut visuals, &mut render_assets, &mut emit);

        let runtime_ui_root = find_named_root(&world, RUNTIME_UI_ROOT_NAME);
        let paint_panel_root = world
            .find_component(runtime_ui_root, PAINT_PANEL_ROOT_SELECTOR)
            .expect("paint panel");

        push_asset_and_panel_focus(&world, &mut systems, paint_panel_root);
        let _ = systems.process_signals(
            &mut world,
            &mut visuals,
            &mut render_assets,
            &mut emit,
            100_000,
        );
        systems.rx.begin_frame();
        let _ = systems.process_signals(
            &mut world,
            &mut visuals,
            &mut render_assets,
            &mut emit,
            100_000,
        );
        systems.rx.begin_frame();
        let _ = systems.process_signals(
            &mut world,
            &mut visuals,
            &mut render_assets,
            &mut emit,
            100_000,
        );
        push_click(&mut systems, paint_panel_root);
        let _ = systems.process_signals(
            &mut world,
            &mut visuals,
            &mut render_assets,
            &mut emit,
            100_000,
        );
        systems.rx.begin_frame();
        let _ = systems.process_signals(
            &mut world,
            &mut visuals,
            &mut render_assets,
            &mut emit,
            100_000,
        );

        push_drag_place(&mut systems, renderable_b);
        let _ = systems.process_signals(
            &mut world,
            &mut visuals,
            &mut render_assets,
            &mut emit,
            100_000,
        );
        systems.process_commands(&mut world, &mut visuals, &mut render_assets, &mut emit);

        assert_eq!(
            count_named_descendants(&world, editor_a, "painted_asset_root"),
            0
        );
        assert_eq!(
            count_named_descendants(&world, editor_b, "painted_asset_root"),
            1
        );
    }

    #[test]
    fn paint_tool_line_is_explicitly_unsupported() {
        let (
            mut world,
            mut emit,
            mut visuals,
            mut systems,
            mut render_assets,
            editor_root,
            _scene_root,
            renderable,
            _paint_panel_root,
        ) = init_editor_fixture();

        {
            let mut state = systems.editor_paint.shared_state.lock().unwrap();
            state.selected_tool = PaintTool::Line;
        }

        push_drag_place(&mut systems, renderable);
        let _ = systems.process_signals(
            &mut world,
            &mut visuals,
            &mut render_assets,
            &mut emit,
            100_000,
        );
        systems.process_commands(&mut world, &mut visuals, &mut render_assets, &mut emit);

        assert_eq!(
            count_named_descendants(&world, editor_root, "painted_asset_root"),
            0,
            "Line tool should NOT place assets on click (NOOP)"
        );
    }

    #[test]
    fn color_tool_recolors_hit_without_asset_selection() {
        let (
            mut world,
            mut emit,
            mut visuals,
            mut systems,
            mut render_assets,
            editor_root,
            _scene_root,
            renderable,
            _paint_panel_root,
        ) = init_editor_fixture();

        {
            let mut state = systems.editor_paint.shared_state.lock().unwrap();
            state.selected_tool = PaintTool::Color;
            state.selected_asset = None;
            state.selected_color = Some([0.2, 0.4, 0.8, 1.0]);
        }

        push_click(&mut systems, renderable);
        let _ = systems.process_signals(
            &mut world,
            &mut visuals,
            &mut render_assets,
            &mut emit,
            100_000,
        );
        systems.process_commands(&mut world, &mut visuals, &mut render_assets, &mut emit);

        assert_eq!(
            count_named_descendants(&world, editor_root, "painted_asset_root"),
            0,
            "Color changes an existing target; it does not place an asset"
        );
        let color = world
            .find_component(renderable, "Color")
            .or_else(|| {
                world.parent_of(renderable).filter(|parent| {
                    world
                        .get_component_by_id_as::<ColorComponent>(*parent)
                        .is_some()
                })
            })
            .expect("target color");
        assert_eq!(
            world
                .get_component_by_id_as::<ColorComponent>(color)
                .expect("color component")
                .rgba,
            [0.2, 0.4, 0.8, 1.0]
        );
    }

    #[test]
    fn paint_tool_spray_can_scatters_assets() {
        let (
            mut world,
            mut emit,
            mut visuals,
            mut systems,
            mut render_assets,
            editor_root,
            _scene_root,
            renderable,
            _paint_panel_root,
        ) = init_editor_fixture();

        {
            let mut state = systems.editor_paint.shared_state.lock().unwrap();
            state.selected_tool = PaintTool::SprayCan;
        }

        // Click hit point is [0.0, 0.0, 0.5] in push_click
        push_drag_place(&mut systems, renderable);
        let _ = systems.process_signals(
            &mut world,
            &mut visuals,
            &mut render_assets,
            &mut emit,
            100_000,
        );
        systems.process_commands(&mut world, &mut visuals, &mut render_assets, &mut emit);

        assert_eq!(
            count_named_descendants(&world, editor_root, "painted_asset_root"),
            1,
            "Spray Can tool should place 1 asset"
        );

        let painted_root = world
            .find_component(editor_root, "[name='painted_asset_root']")
            .expect("painted asset root");
        let transform = world
            .get_component_by_id_as::<TransformComponent>(painted_root)
            .expect("transform");
        let position = transform.transform.translation;

        // Since Spray Can places with random offset, it should NOT be exactly at [0.0, 0.0, 0.5].
        let dx = position[0] - 0.0;
        let dz = position[2] - 0.5;
        let dist = (dx * dx + dz * dz).sqrt();
        assert!(
            dist > 0.0,
            "Spray Can should offset the asset placement by a random distance: position={:?}",
            position
        );
        assert!(
            dist <= 1.5,
            "Spray Can offset should be at most 1.5 units: position={:?}",
            position
        );
    }

    #[test]
    fn paint_tool_erase_removes_painted_assets() {
        let (
            mut world,
            mut emit,
            mut visuals,
            mut systems,
            mut render_assets,
            editor_root,
            _scene_root,
            renderable,
            _paint_panel_root,
        ) = init_editor_fixture();

        // 1. First, place an asset using Free Draw
        push_drag_place(&mut systems, renderable);
        let _ = systems.process_signals(
            &mut world,
            &mut visuals,
            &mut render_assets,
            &mut emit,
            100_000,
        );
        systems.process_commands(&mut world, &mut visuals, &mut render_assets, &mut emit);

        assert_eq!(
            count_named_descendants(&world, editor_root, "painted_asset_root"),
            1,
            "expected 1 painted asset root initially"
        );

        let painted_root = world
            .find_component(editor_root, "[name='painted_asset_root']")
            .expect("painted asset root");
        let painted_renderable = world
            .find_component(painted_root, "Renderable")
            .expect("painted renderable");

        // 2. Select Erase tool
        {
            let mut state = systems.editor_paint.shared_state.lock().unwrap();
            state.selected_tool = PaintTool::Erase;
        }

        // 3. Click directly on the painted renderable to erase it
        push_click(&mut systems, painted_renderable);
        let _ = systems.process_signals(
            &mut world,
            &mut visuals,
            &mut render_assets,
            &mut emit,
            100_000,
        );
        systems.process_commands(&mut world, &mut visuals, &mut render_assets, &mut emit);

        assert_eq!(
            count_named_descendants(&world, editor_root, "painted_asset_root"),
            0,
            "Erase tool should remove the painted asset subtree"
        );
    }
}
const PAINT_DEBUG_LOGS: bool = false;
