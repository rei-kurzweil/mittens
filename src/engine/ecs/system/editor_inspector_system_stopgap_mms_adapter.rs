use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use crate::engine::ecs::component::{
    EditorPanel, EditorUIComponent, EditorUIPanelSpec, SelectionEntry,
};
use crate::engine::ecs::signals::RxWorld;
use crate::engine::ecs::system::GridSystem;
use crate::engine::ecs::system::data_renderer_system::DataRendererSystem;
use crate::engine::ecs::system::editor::context::EditorContextState;
use crate::engine::ecs::system::editor::grid_panel::{
    EDITOR_WORKSPACE_GRIDS_CHANGED, GRID_PANEL_ROOT_SELECTOR, GRID_PANEL_SELECTION_SELECTOR,
    GridPanelClickOutcome, handle_grid_panel_click, rerender_grid_panel_from_context,
};
use crate::engine::ecs::system::editor::inspector_panel::{
    InspectorPanelModel, InspectorWorkspaceState, build_inspector_panel_models,
    focus_panel_from_descendant_click, handle_inspector_panel_workspace_click,
    inspector_panel_instance_id_on_root, rerender_inspector_panels,
    sync_and_refresh_inspector_panels, update_inspector_panel_instance_tree,
    world_panel_selection_matches_editor_context,
};
use crate::engine::ecs::system::editor::panel_bootstrap::reconcile_editor_panel_layout;
use crate::engine::ecs::system::editor::pose_panel::{
    activate_pose_panel_for_selection, handle_pose_panel_click,
    handle_pose_panel_text_input_changed, rerender_pose_panel,
};
use crate::engine::ecs::system::editor::settings_panel::{
    EDITOR_SETTINGS_PANEL_ROOT_SELECTOR, EDITOR_SETTINGS_SELECTION_SELECTOR,
    handle_editor_settings_panel_click, sync_editor_settings_panel_selection,
};
use crate::engine::ecs::system::editor::workspace::{
    EditorWorkspaceRuntime, install_panel_focus_sync_handler,
};
use crate::engine::ecs::system::editor::world_panel::{
    AuthoredSceneNodePolicy, AuthoredWorldPanelSceneModel, PANEL_CONTENT_SLOT_SELECTOR,
    WORLD_PANEL_ROOT_SELECTOR, WORLD_PANEL_SELECTION_NAME, WORLD_PANEL_SELECTION_SELECTOR,
    WorldPanelModel, apply_world_panel_semantic_selection, authored_scene_node_policy,
    build_world_panel_model, handle_panel_button_click, handle_world_panel_item_click,
    panel_status_text, rebuild_world_panel_scene_model, register_editor_root,
    rerender_world_panel_content, rerender_world_panel_for_context, rerender_world_panel_status,
    sync_world_panel_selection, world_panel_scene_path,
};
use crate::engine::ecs::system::panel_system::{
    PANEL_LAYOUT_SELECTION_NAME, PanelControlKind, PanelKind, PanelSlotKind, is_descendant_or_self,
    panel_body_removed, panel_layout_root_id, restore_panel_body,
};
use crate::engine::ecs::{ComponentId, EventSignal, IntentValue, SignalEmitter, SignalKind, World};

const PAINT_PANEL_ROOT_SELECTOR: &str = "#paint_panel_root";
const INSPECTOR_PANEL_ROOT_SELECTOR: &str = "#inspector_panel_root";
const INSPECTOR_PANEL_SELECTION_SELECTOR: &str = "#inspector_panel_selection";
const PANEL_STATUS_WRAP_SELECTOR: &str = "#save_status_wrap";
const PAINT_TOOL_SELECTION_SELECTOR: &str = "#paint_tool_selection";
const PANEL_PATH_INPUT_SELECTOR: &str = "#path_input";

#[derive(Debug)]
pub(crate) struct EditorInspectorSystemStopgapMmsAdapter {
    workspace_runtime: EditorWorkspaceRuntime,
    editor_context_state: Option<Arc<Mutex<EditorContextState>>>,
    working_file_path: Arc<Mutex<PathBuf>>,
    world_panel_scene_model: Arc<Mutex<AuthoredWorldPanelSceneModel>>,
    inspector_workspace_state: Arc<Mutex<InspectorWorkspaceState>>,
    rendered_inspector_models: Arc<Mutex<Vec<InspectorPanelModel>>>,
    data_renderer: Arc<Mutex<DataRendererSystem>>,
    selected_panels: Vec<EditorPanel>,
    selected_panel_specs: Vec<EditorUIPanelSpec>,
}

impl Default for EditorInspectorSystemStopgapMmsAdapter {
    fn default() -> Self {
        Self {
            workspace_runtime: EditorWorkspaceRuntime::default(),
            editor_context_state: None,
            working_file_path: Arc::new(Mutex::new(world_panel_scene_path())),
            world_panel_scene_model: Arc::new(Mutex::new(AuthoredWorldPanelSceneModel::default())),
            inspector_workspace_state: Arc::new(Mutex::new(InspectorWorkspaceState::default())),
            rendered_inspector_models: Arc::new(Mutex::new(Vec::new())),
            data_renderer: Arc::new(Mutex::new(DataRendererSystem::new())),
            selected_panels: EditorPanel::ALL.to_vec(),
            selected_panel_specs: EditorPanel::ALL
                .into_iter()
                .map(EditorUIPanelSpec::new)
                .collect(),
        }
    }
}

fn editor_memory_marker(label: &str) {
    let _ = label;
}

impl EditorInspectorSystemStopgapMmsAdapter {
    pub fn setup_panels_for_editor(
        &mut self,
        rx: &mut RxWorld,
        world: &mut World,
        render_assets: &mut crate::engine::graphics::RenderAssets,
        emit: &mut dyn SignalEmitter,
        editor_root: ComponentId,
        world_panel_pos: (f32, f32, f32),
        _inspector_panel_pos: (f32, f32, f32),
        editor_context_state: Arc<Mutex<EditorContextState>>,
        asset_system: &crate::engine::ecs::system::AssetSystem,
    ) {
        editor_memory_marker("editor setup_panels_for_editor:start");
        self.editor_context_state = Some(Arc::clone(&editor_context_state));
        let runtime_ui_root = self
            .workspace_runtime
            .get_or_create_editor_ui_root(world, world_panel_pos);
        self.selected_panel_specs = world
            .get_component_by_id_as::<EditorUIComponent>(runtime_ui_root)
            .map(|ui| ui.panel_specs().to_vec())
            .unwrap_or_else(|| {
                EditorPanel::ALL
                    .into_iter()
                    .map(EditorUIPanelSpec::new)
                    .collect()
            });
        self.selected_panels = self
            .selected_panel_specs
            .iter()
            .map(|spec| spec.panel)
            .collect();
        editor_memory_marker("editor setup_panels_for_editor:after runtime ui root");

        register_editor_root(self.workspace_runtime.installed_editor_roots(), editor_root);
        editor_memory_marker("editor setup_panels_for_editor:after register_editor_root");
        if self.selected_panels.contains(&EditorPanel::Grid) {
            GridSystem::new().ensure_default_grid(world, emit, editor_root);
        }
        editor_memory_marker("editor setup_panels_for_editor:after ensure_default_grid");
        if self.selected_panels.contains(&EditorPanel::World)
            || self.selected_panels.contains(&EditorPanel::Inspector)
        {
            rebuild_world_panel_scene_model(
                &self.world_panel_scene_model,
                world,
                self.workspace_runtime.installed_editor_roots(),
            );
        }
        editor_memory_marker(
            "editor setup_panels_for_editor:after rebuild_world_panel_scene_model",
        );

        let editor_context = self.editor_context();
        {
            let mut workspace = self
                .inspector_workspace_state
                .lock()
                .expect("inspector workspace mutex poisoned");
            if self.selected_panels.contains(&EditorPanel::Inspector) {
                workspace.ensure_default_panel(
                    editor_root,
                    editor_context
                        .selected_component
                        .or(editor_context.active_editor),
                );
            }
        }
        editor_memory_marker("editor setup_panels_for_editor:after ensure_default_panel");
        let model = if self.selected_panels.contains(&EditorPanel::World) {
            build_world_panel_model(
                world,
                &editor_context,
                &self
                    .world_panel_scene_model
                    .lock()
                    .expect("world panel scene model mutex poisoned"),
            )
        } else {
            WorldPanelModel {
                title: "World".to_string(),
                rows: Vec::new(),
                selected_index: None,
            }
        };
        editor_memory_marker("editor setup_panels_for_editor:after build_world_panel_model");
        let inspector_models = if self.selected_panels.contains(&EditorPanel::Inspector) {
            build_inspector_panel_models(
                world,
                &self
                    .world_panel_scene_model
                    .lock()
                    .expect("world panel scene model mutex poisoned"),
                &self
                    .inspector_workspace_state
                    .lock()
                    .expect("inspector workspace mutex poisoned"),
            )
        } else {
            Vec::new()
        };
        editor_memory_marker("editor setup_panels_for_editor:after build_inspector_panel_models");

        {
            let working_file_path = self
                .working_file_path
                .lock()
                .expect("working file path mutex poisoned");
            editor_memory_marker("editor setup_panels_for_editor:before reconcile_panel_layout");
            reconcile_editor_panel_layout(
                world,
                render_assets,
                emit,
                self.workspace_runtime.panel_layout_spawned_mut(),
                runtime_ui_root,
                editor_root,
                (0.0, 0.0, 0.0),
                &self.selected_panel_specs,
                &model,
                &inspector_models,
                &self.rendered_inspector_models,
                &working_file_path,
                asset_system,
                &mut *self
                    .data_renderer
                    .lock()
                    .expect("data renderer mutex poisoned"),
            );
        }
        editor_memory_marker("editor setup_panels_for_editor:after reconcile_panel_layout");

        if let Some(mount_root) = self.workspace_runtime.find_panel_mount_root(world) {
            self.workspace_runtime
                .resolve_and_cache_static_panels(world, editor_root, mount_root);
        }

        editor_memory_marker("editor setup_panels_for_editor:before refresh_world_panels");
        self.refresh_world_panels(world, emit);
        editor_memory_marker("editor setup_panels_for_editor:after refresh_world_panels");

        self.install_shared_panel_handlers(rx, runtime_ui_root);
        editor_memory_marker("editor setup_panels_for_editor:after install_shared_panel_handlers");
        self.install_editor_refresh_handlers(rx, editor_root);
        editor_memory_marker("editor setup_panels_for_editor:end");
    }

    fn install_shared_panel_handlers(&mut self, rx: &mut RxWorld, panel_query_root: ComponentId) {
        if self.workspace_runtime.panel_handler_installed() {
            return;
        }
        self.workspace_runtime.mark_panel_handler_installed();

        let topology_installed_editor_roots =
            Arc::clone(self.workspace_runtime.installed_editor_roots());
        let topology_pending_refreshes = Arc::clone(
            self.workspace_runtime
                .pending_world_panel_topology_refreshes(),
        );
        rx.add_global_handler_closure_named(
            SignalKind::ParentChanged,
            Some("editor_world_panel_topology_refresh".to_string()),
            move |world, emit, signal| {
                let Some(EventSignal::ParentChanged {
                    child,
                    old_parent,
                    new_parent,
                }) = signal.event.as_ref()
                else {
                    return;
                };
                let Some(editor_root) = editor_root_for_topology_change(
                    world,
                    *child,
                    *old_parent,
                    *new_parent,
                    &topology_installed_editor_roots,
                ) else {
                    return;
                };

                let mut pending = topology_pending_refreshes
                    .lock()
                    .expect("world panel topology refresh mutex poisoned");
                if pending.insert(editor_root) {
                    emit.push_intent_now(
                        editor_root,
                        IntentValue::RefreshEditorWorldPanel { editor_root },
                    );
                }
            },
        );

        rx.add_handler_closure(
            SignalKind::Click,
            panel_query_root,
            move |world, emit, signal| {
                let Some(EventSignal::Click { renderable, .. }) = signal.event.as_ref() else {
                    return;
                };
                let mut current = Some(*renderable);
                let mut toggle = None;
                while let Some(id) = current {
                    if world.component_label(id) == Some("accordion_toggle") {
                        toggle = Some(id);
                        break;
                    }
                    if id == panel_query_root {
                        break;
                    }
                    current = world.parent_of(id);
                }
                let Some(toggle) = toggle else {
                    return;
                };
                let Some(title_bar) = world.parent_of(toggle) else {
                    return;
                };
                let Some(private_layout_root) = world.parent_of(title_bar) else {
                    return;
                };
                let Some(panel_root) = world.parent_of(private_layout_root) else {
                    return;
                };
                let Some(mount) = world.find_component(panel_root, "#accordion_body_mount") else {
                    return;
                };
                if let Some(body) = world.find_component(mount, "#accordion_body") {
                    emit.push_intent_now(body, IntentValue::RemoveSubtree { component_id: body });
                    emit.push_event(
                        panel_root,
                        EventSignal::DataEvent {
                            name: "AccordionMinimized".to_string(),
                            payload: Some(mount),
                        },
                    );
                } else {
                    emit.push_event(
                        panel_root,
                        EventSignal::DataEvent {
                            name: "AccordionRestoreRequested".to_string(),
                            payload: Some(mount),
                        },
                    );
                }
            },
        );

        let accordion_panels = self.workspace_runtime.mounted_panels_handle();
        let accordion_renderer = Arc::clone(&self.data_renderer);
        let accordion_context = self
            .editor_context_state
            .as_ref()
            .expect("editor context state installed")
            .clone();
        let accordion_scene_model = Arc::clone(&self.world_panel_scene_model);
        let accordion_path = Arc::clone(&self.working_file_path);
        let accordion_inspector_models = Arc::clone(&self.rendered_inspector_models);
        rx.add_handler_closure(
            SignalKind::DataEvent,
            panel_query_root,
            move |world, emit, signal| {
                let Some(EventSignal::DataEvent {
                    name,
                    payload: Some(mount),
                }) = signal.event.as_ref()
                else {
                    return;
                };
                if name != "AccordionMinimized" && name != "AccordionRestoreRequested" {
                    return;
                }
                let mut panels = accordion_panels
                    .lock()
                    .expect("mounted panels mutex poisoned");
                let panel = panels.values_mut().find(|panel| {
                    panel.root == signal.scope
                        || is_descendant_or_self(world, panel.root, signal.scope)
                });
                if panel.is_none() {
                    let mut instance_root = Some(signal.scope);
                    let mut inspector_id = None;
                    while let Some(id) = instance_root {
                        if let Some(found) = inspector_panel_instance_id_on_root(world, id) {
                            inspector_id = Some(found);
                            break;
                        }
                        instance_root = world.parent_of(id);
                    }
                    let Some(instance_root) = instance_root else { return; };
                    let Some(inspector_id) = inspector_id else { return; };
                    let mut renderer = accordion_renderer
                        .lock()
                        .expect("data renderer mutex poisoned");
                    if name == "AccordionMinimized" {
                        renderer.forget_removed_slots(world);
                        return;
                    }
                    if world.find_component(*mount, "#accordion_body").is_some() {
                        return;
                    }
                    let Ok(ce) = crate::scripting::module_calls::materialize_module_export(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/components/internal/panels.mms"), "inspector_panel_body", &Vec::new()) else { return; };
                    let Ok(body) = crate::scripting::component_registry::spawn_tree(&ce, None, world, emit) else { return; };
                    if world.add_child(*mount, body).is_err() {
                        let _ = world.remove_component_subtree(body);
                        return;
                    }
                    let models = accordion_inspector_models
                        .lock()
                        .expect("rendered inspector models mutex poisoned");
                    if let Some(model) = models.iter().find(|model| model.panel_id == inspector_id) {
                        update_inspector_panel_instance_tree(
                            world, emit, instance_root, model, None, &mut renderer,
                        );
                    }
                    return;
                }
                let panel = panel.expect("checked above");
                let mut renderer = accordion_renderer
                    .lock()
                    .expect("data renderer mutex poisoned");
                if name == "AccordionMinimized" {
                    panel_body_removed(world, panel, *mount, &mut renderer);
                    return;
                }
                if panel.panel_kind == PanelKind::World
                    && let Some(spec) = panel.body_spec.as_mut()
                {
                    spec.args = vec![crate::scripting::object::Value::String(
                        accordion_path
                            .lock()
                            .expect("working file path mutex poisoned")
                            .to_string_lossy()
                            .to_string(),
                    )];
                }
                let Ok(true) = restore_panel_body(world, emit, panel, *mount) else {
                    return;
                };
                let context = accordion_context
                    .lock()
                    .expect("editor context mutex poisoned")
                    .clone();
                match panel.panel_kind {
                    PanelKind::World => {
                        if let (Some(content), Some(selection)) = (
                            panel.slots.get(&PanelSlotKind::List).copied(),
                            panel.controls.get(&PanelControlKind::Selection).copied(),
                        ) {
                            let model = build_world_panel_model(
                                world,
                                &context,
                                &accordion_scene_model
                                    .lock()
                                    .expect("world panel model mutex poisoned"),
                            );
                            rerender_world_panel_content(
                                world,
                                emit,
                                content,
                                selection,
                                &model.rows,
                                model.selected_index,
                                &mut renderer,
                            );
                        }
                    }
                    PanelKind::Grid => rerender_grid_panel_from_context(
                        world,
                        emit,
                        panel_query_root,
                        &context,
                        &mut renderer,
                    ),
                    PanelKind::Pose => {
                        rerender_pose_panel(world, emit, panel_query_root, &mut renderer)
                    }
                    PanelKind::Settings => sync_editor_settings_panel_selection(
                        world,
                        emit,
                        panel_query_root,
                        &context,
                    ),
                    _ => {}
                }
            },
        );

        let editor_context_state = self
            .editor_context_state
            .as_ref()
            .expect("editor context state must be installed before panels")
            .clone();
        let working_file_path_mutex = Arc::clone(&self.working_file_path);

        let input_changed_path_mutex = Arc::clone(&working_file_path_mutex);
        rx.add_handler_closure(
            SignalKind::TextInputChanged,
            panel_query_root,
            move |world, _emit, signal| {
                let Some(EventSignal::TextInputChanged {
                    component_id, text, ..
                }) = signal.event.as_ref()
                else {
                    return;
                };

                if let Some(target) =
                    world.find_component(panel_query_root, PANEL_PATH_INPUT_SELECTOR)
                {
                    if target == *component_id {
                        let mut path = input_changed_path_mutex
                            .lock()
                            .expect("working file path mutex poisoned");
                        *path = PathBuf::from(text);
                    }
                }
                let _ = handle_pose_panel_text_input_changed(
                    world,
                    panel_query_root,
                    *component_id,
                    text,
                );
            },
        );

        let click_path_mutex = Arc::clone(&working_file_path_mutex);
        let click_editor_context_state = editor_context_state.clone();
        let click_world_panel_scene_model = Arc::clone(&self.world_panel_scene_model);
        let click_installed_editor_roots =
            Arc::clone(self.workspace_runtime.installed_editor_roots());
        let click_inspector_workspace_state = Arc::clone(&self.inspector_workspace_state);
        let click_rendered_inspector_models = Arc::clone(&self.rendered_inspector_models);
        let click_data_renderer = Arc::clone(&self.data_renderer);
        rx.add_handler_closure(
            SignalKind::Click,
            panel_query_root,
            move |world, emit, signal| {
                let Some(EventSignal::Click { renderable, .. }) = signal.event.as_ref() else {
                    return;
                };

                focus_panel_from_descendant_click(world, emit, panel_query_root, *renderable);
                handle_inspector_panel_workspace_click(
                    world,
                    emit,
                    panel_query_root,
                    *renderable,
                    &click_world_panel_scene_model,
                    &click_inspector_workspace_state,
                    &click_rendered_inspector_models,
                    &mut *click_data_renderer
                        .lock()
                        .expect("data renderer mutex poisoned"),
                );
                if handle_editor_settings_panel_click(
                    world,
                    emit,
                    panel_query_root,
                    *renderable,
                    &click_editor_context_state,
                    &click_installed_editor_roots,
                ) {
                    return;
                }
                let grid_click_outcome = {
                    let mut data_renderer = click_data_renderer
                        .lock()
                        .expect("data renderer mutex poisoned");
                    handle_grid_panel_click(
                        world,
                        emit,
                        panel_query_root,
                        *renderable,
                        &click_editor_context_state,
                        &click_installed_editor_roots,
                        &mut data_renderer,
                    )
                };
                match grid_click_outcome {
                    GridPanelClickOutcome::NotHandled => {}
                    GridPanelClickOutcome::Handled => return,
                }

                if handle_pose_panel_click(
                    world,
                    emit,
                    panel_query_root,
                    *renderable,
                    &click_editor_context_state,
                    &mut *click_data_renderer
                        .lock()
                        .expect("data renderer mutex poisoned"),
                ) {
                    return;
                }

                let Some(world_panel_root) =
                    world.find_component(panel_query_root, WORLD_PANEL_ROOT_SELECTOR)
                else {
                    return;
                };
                if !is_descendant_or_self(world, world_panel_root, *renderable) {
                    return;
                }

                let Some(status_wrap) =
                    world.find_component(world_panel_root, PANEL_STATUS_WRAP_SELECTOR)
                else {
                    return;
                };

                let working_file_path = click_path_mutex
                    .lock()
                    .expect("working file path mutex poisoned");

                if let Some(status_text) =
                    handle_panel_button_click(world, emit, *renderable, &working_file_path)
                {
                    if panel_status_text(world, world_panel_root).as_deref()
                        != Some(status_text.as_str())
                    {
                        rerender_world_panel_status(
                            world,
                            emit,
                            world_panel_root,
                            status_wrap,
                            &status_text,
                        );
                    }

                    {
                        let mut dr = click_data_renderer
                            .lock()
                            .expect("data renderer mutex poisoned");
                        refresh_all_panel_models(
                            world,
                            emit,
                            panel_query_root,
                            &click_editor_context_state,
                            &click_world_panel_scene_model,
                            &click_inspector_workspace_state,
                            &click_installed_editor_roots,
                            &click_rendered_inspector_models,
                            true,
                            &mut *dr,
                        );
                    }
                    return;
                }

                if handle_world_panel_item_click(
                    world,
                    emit,
                    world_panel_root,
                    *renderable,
                    &click_editor_context_state,
                ) {
                    sync_and_refresh_inspector_panels(
                        world,
                        emit,
                        panel_query_root,
                        &click_editor_context_state,
                        &click_world_panel_scene_model,
                        &click_inspector_workspace_state,
                        &click_rendered_inspector_models,
                        &mut *click_data_renderer
                            .lock()
                            .expect("data renderer mutex poisoned"),
                    );
                }
            },
        );

        let world_selection_editor_context_state = editor_context_state.clone();
        let world_selection_scene_model = Arc::clone(&self.world_panel_scene_model);
        let world_selection_inspector_workspace_state = Arc::clone(&self.inspector_workspace_state);
        let world_selection_rendered_inspector_models = Arc::clone(&self.rendered_inspector_models);
        let world_selection_data_renderer = Arc::clone(&self.data_renderer);
        rx.add_handler_closure(
            SignalKind::SelectionChanged,
            panel_query_root,
            move |world, emit, signal| {
                let Some(EventSignal::SelectionChanged {
                    selection_root,
                    selected_component: _,
                    selected_payload: _,
                    ..
                }) = signal.event.as_ref()
                else {
                    return;
                };

                let is_world_panel_selection = world.component_label(*selection_root)
                    == Some(WORLD_PANEL_SELECTION_NAME)
                    || world.find_component(
                        panel_query_root,
                        &format!("#{WORLD_PANEL_SELECTION_NAME}"),
                    ) == Some(*selection_root);
                if !is_world_panel_selection {
                    return;
                }

                if world_panel_selection_matches_editor_context(
                    world,
                    &world_selection_editor_context_state,
                    *selection_root,
                ) {
                    return;
                }
                let Some(world_panel_root) =
                    world.find_component(panel_query_root, WORLD_PANEL_ROOT_SELECTOR)
                else {
                    return;
                };
                let Some(status_wrap) =
                    world.find_component(world_panel_root, PANEL_STATUS_WRAP_SELECTOR)
                else {
                    return;
                };
                if apply_world_panel_semantic_selection(
                    world,
                    emit,
                    *selection_root,
                    world_panel_root,
                    status_wrap,
                    &world_selection_editor_context_state,
                ) {
                    sync_and_refresh_inspector_panels(
                        world,
                        emit,
                        panel_query_root,
                        &world_selection_editor_context_state,
                        &world_selection_scene_model,
                        &world_selection_inspector_workspace_state,
                        &world_selection_rendered_inspector_models,
                        &mut *world_selection_data_renderer
                            .lock()
                            .expect("data renderer mutex poisoned"),
                    );
                }

                let Some(panel_layout_selection) = world
                    .find_component(panel_query_root, &format!("#{PANEL_LAYOUT_SELECTION_NAME}"))
                else {
                    return;
                };

                emit.push_intent_now(
                    panel_layout_selection,
                    IntentValue::SelectionSet {
                        component_id: panel_layout_selection,
                        entries: vec![SelectionEntry {
                            index: None,
                            component: world_panel_root,
                        }],
                        primary: Some(world_panel_root),
                    },
                );
            },
        );

        install_panel_focus_sync_handler(
            rx,
            panel_query_root,
            EDITOR_SETTINGS_SELECTION_SELECTOR,
            EDITOR_SETTINGS_PANEL_ROOT_SELECTOR,
        );
        install_panel_focus_sync_handler(
            rx,
            panel_query_root,
            INSPECTOR_PANEL_SELECTION_SELECTOR,
            INSPECTOR_PANEL_ROOT_SELECTOR,
        );
        install_panel_focus_sync_handler(
            rx,
            panel_query_root,
            PAINT_TOOL_SELECTION_SELECTOR,
            PAINT_PANEL_ROOT_SELECTOR,
        );
        install_panel_focus_sync_handler(rx, panel_query_root, "#assets_selection", "#assets_root");
        install_panel_focus_sync_handler(
            rx,
            panel_query_root,
            GRID_PANEL_SELECTION_SELECTOR,
            GRID_PANEL_ROOT_SELECTOR,
        );

        let pose_data_renderer = Arc::clone(&self.data_renderer);
        rx.add_handler_closure(
            SignalKind::DataEvent,
            panel_query_root,
            move |world, emit, signal| {
                let Some(EventSignal::DataEvent { name, .. }) = signal.event.as_ref() else {
                    return;
                };

                if name == "pose_captured" {
                    rerender_pose_panel(
                        world,
                        emit,
                        panel_query_root,
                        &mut *pose_data_renderer
                            .lock()
                            .expect("data renderer mutex poisoned"),
                    );
                }
            },
        );

        let grid_data_renderer = Arc::clone(&self.data_renderer);
        rx.add_handler_closure(
            SignalKind::DataEvent,
            panel_query_root,
            move |world, emit, signal| {
                let Some(EventSignal::DataEvent { name, .. }) = signal.event.as_ref() else {
                    return;
                };

                if name == EDITOR_WORKSPACE_GRIDS_CHANGED {
                    let editor_context = EditorContextState::default();
                    rerender_grid_panel_from_context(
                        world,
                        emit,
                        panel_query_root,
                        &editor_context,
                        &mut *grid_data_renderer
                            .lock()
                            .expect("data renderer mutex poisoned"),
                    );
                }
            },
        );
    }

    fn install_editor_refresh_handlers(&mut self, rx: &mut RxWorld, editor_root: ComponentId) {
        let already_installed = self
            .workspace_runtime
            .refresh_handler_editor_roots()
            .lock()
            .expect("refresh handler editor roots mutex poisoned")
            .contains(&editor_root);
        if already_installed {
            return;
        }
        register_editor_root(
            self.workspace_runtime.refresh_handler_editor_roots(),
            editor_root,
        );

        let panel_query_root = self.workspace_runtime.runtime_ui_root_handle();
        let editor_context_state = self
            .editor_context_state
            .as_ref()
            .expect("editor context state must be installed before panels")
            .clone();
        let world_panel_scene_model = Arc::clone(&self.world_panel_scene_model);
        let inspector_workspace_state = Arc::clone(&self.inspector_workspace_state);
        let rendered_inspector_models = Arc::clone(&self.rendered_inspector_models);
        let selection_data_renderer = Arc::clone(&self.data_renderer);
        let pose_activation_panel_query_root = Arc::clone(&panel_query_root);
        let pose_activation_data_renderer = Arc::clone(&self.data_renderer);
        rx.add_handler_closure_named(
            SignalKind::SelectionChanged,
            editor_root,
            Some("editor_pose_activation".to_string()),
            move |world, emit, signal| {
                let Some(EventSignal::SelectionChanged {
                    selection_root,
                    selected_component,
                    ..
                }) = signal.event.as_ref()
                else {
                    return;
                };
                if *selection_root != editor_root {
                    return;
                }
                let Some(panel_query_root) = *pose_activation_panel_query_root
                    .lock()
                    .expect("runtime ui root mutex poisoned")
                else {
                    return;
                };
                activate_pose_panel_for_selection(
                    world,
                    emit,
                    panel_query_root,
                    *selected_component,
                    &mut *pose_activation_data_renderer
                        .lock()
                        .expect("data renderer mutex poisoned"),
                );
            },
        );
        rx.add_handler_closure_named(
            SignalKind::SelectionChanged,
            editor_root,
            Some("editor_panel_refresh".to_string()),
            move |world, emit, signal| {
                let Some(EventSignal::SelectionChanged { selection_root, .. }) =
                    signal.event.as_ref()
                else {
                    return;
                };
                if *selection_root != editor_root {
                    return;
                }
                let Some(panel_query_root) = *panel_query_root
                    .lock()
                    .expect("runtime ui root mutex poisoned")
                else {
                    return;
                };
                sync_world_panel_selection(
                    world,
                    emit,
                    panel_query_root,
                    &editor_context_state,
                    &world_panel_scene_model,
                );
                sync_and_refresh_inspector_panels(
                    world,
                    emit,
                    panel_query_root,
                    &editor_context_state,
                    &world_panel_scene_model,
                    &inspector_workspace_state,
                    &rendered_inspector_models,
                    &mut *selection_data_renderer
                        .lock()
                        .expect("data renderer mutex poisoned"),
                );
            },
        );
    }

    pub fn refresh_world_panel_after_topology_change(
        &mut self,
        world: &mut World,
        emit: &mut dyn SignalEmitter,
        editor_root: ComponentId,
    ) {
        let was_pending = self
            .workspace_runtime
            .pending_world_panel_topology_refreshes()
            .lock()
            .expect("world panel topology refresh mutex poisoned")
            .remove(&editor_root);
        let has_world_panel = self.selected_panels.contains(&EditorPanel::World);
        if !was_pending || !has_world_panel {
            return;
        }
        let Some(panel_query_root) = self.workspace_runtime.current_runtime_ui_root() else {
            return;
        };
        let editor_context = self.editor_context();
        rerender_world_panel_for_context(
            world,
            emit,
            panel_query_root,
            &editor_context,
            &self.world_panel_scene_model,
            self.workspace_runtime.installed_editor_roots(),
            &mut *self
                .data_renderer
                .lock()
                .expect("data renderer mutex poisoned"),
        );
    }

    fn editor_context(&self) -> EditorContextState {
        self.editor_context_state
            .as_ref()
            .expect("editor context state must be installed before panels")
            .lock()
            .expect("editor context state mutex poisoned")
            .clone()
    }

    fn refresh_world_panels(&self, world: &mut World, emit: &mut dyn SignalEmitter) {
        editor_memory_marker("editor refresh_world_panels:start");
        let Some(panel_query_root) = self.workspace_runtime.current_runtime_ui_root() else {
            return;
        };

        let editor_context = self.editor_context();
        if let Some(world_panel) = self.workspace_runtime.panel_instance(PanelKind::World)
            && let Some(content_slot) = world_panel.slots.get(&PanelSlotKind::List).copied()
            && let Some(selection_root) = world_panel
                .controls
                .get(&PanelControlKind::Selection)
                .copied()
        {
            let model = build_world_panel_model(
                world,
                &editor_context,
                &self
                    .world_panel_scene_model
                    .lock()
                    .expect("world panel scene model mutex poisoned"),
            );
            rerender_world_panel_content(
                world,
                emit,
                content_slot,
                selection_root,
                &model.rows,
                model.selected_index,
                &mut *self
                    .data_renderer
                    .lock()
                    .expect("data renderer mutex poisoned"),
            );
        }

        if self.selected_panels.contains(&EditorPanel::Grid) {
            rerender_grid_panel_from_context(
                world,
                emit,
                panel_query_root,
                &editor_context,
                &mut *self
                    .data_renderer
                    .lock()
                    .expect("data renderer mutex poisoned"),
            );
        }
        editor_memory_marker("editor refresh_world_panels:after rerender_grid_panel");

        if self.selected_panels.contains(&EditorPanel::Pose) {
            rerender_pose_panel(
                world,
                emit,
                panel_query_root,
                &mut *self
                    .data_renderer
                    .lock()
                    .expect("data renderer mutex poisoned"),
            );
        }
        editor_memory_marker("editor refresh_world_panels:after rerender_pose_panel");

        if self.selected_panels.contains(&EditorPanel::Settings) {
            sync_editor_settings_panel_selection(world, emit, panel_query_root, &editor_context);
        }
        editor_memory_marker(
            "editor refresh_world_panels:after sync_editor_settings_panel_selection",
        );

        if !self.selected_panels.contains(&EditorPanel::Inspector) {
            return;
        }
        let inspector_models = build_inspector_panel_models(
            world,
            &self
                .world_panel_scene_model
                .lock()
                .expect("world panel scene model mutex poisoned"),
            &self
                .inspector_workspace_state
                .lock()
                .expect("inspector workspace mutex poisoned"),
        );
        editor_memory_marker("editor refresh_world_panels:after build_inspector_panel_models");
        let Some(bottom_row_root) = panel_layout_root_id(world, panel_query_root) else {
            return;
        };
        rerender_inspector_panels(
            world,
            emit,
            bottom_row_root,
            &inspector_models,
            &self.rendered_inspector_models,
            &mut *self
                .data_renderer
                .lock()
                .expect("data renderer mutex poisoned"),
        );
        editor_memory_marker("editor refresh_world_panels:end");
    }
}

fn editor_root_for_topology_change(
    world: &World,
    child: ComponentId,
    old_parent: Option<ComponentId>,
    new_parent: Option<ComponentId>,
    installed_editor_roots: &Arc<Mutex<Vec<ComponentId>>>,
) -> Option<ComponentId> {
    let roots = installed_editor_roots
        .lock()
        .expect("installed editor roots mutex poisoned")
        .clone();
    for start in [Some(child), new_parent, old_parent].into_iter().flatten() {
        let mut current = Some(start);
        while let Some(component) = current {
            if authored_scene_node_policy(world, component) == AuthoredSceneNodePolicy::Skip {
                break;
            }
            if roots.contains(&component) {
                return Some(component);
            }
            current = world.parent_of(component);
        }
    }
    None
}

fn refresh_all_panel_models(
    world: &mut World,
    emit: &mut dyn SignalEmitter,
    panel_query_root: ComponentId,
    editor_context_state: &Arc<Mutex<EditorContextState>>,
    world_panel_scene_model: &Arc<Mutex<AuthoredWorldPanelSceneModel>>,
    inspector_workspace_state: &Arc<Mutex<InspectorWorkspaceState>>,
    installed_editor_roots: &Arc<Mutex<Vec<ComponentId>>>,
    rendered_inspector_models: &Arc<Mutex<Vec<InspectorPanelModel>>>,
    rebuild_world_panel: bool,
    data_renderer: &mut DataRendererSystem,
) {
    if rebuild_world_panel {
        rebuild_world_panel_scene_model(world_panel_scene_model, world, installed_editor_roots);
    }

    let editor_context = editor_context_state
        .lock()
        .expect("editor context state mutex poisoned")
        .clone();

    let Some(world_panel_root) = world.find_component(panel_query_root, WORLD_PANEL_ROOT_SELECTOR)
    else {
        return;
    };
    if let Some(content_slot) = world.find_component(world_panel_root, PANEL_CONTENT_SLOT_SELECTOR)
        && let Some(selection_root) =
            world.find_component(world_panel_root, WORLD_PANEL_SELECTION_SELECTOR)
    {
        let world_model = build_world_panel_model(
            world,
            &editor_context,
            &world_panel_scene_model
                .lock()
                .expect("world panel scene model mutex poisoned"),
        );
        rerender_world_panel_content(
            world,
            emit,
            content_slot,
            selection_root,
            &world_model.rows,
            world_model.selected_index,
            data_renderer,
        );
    }

    rerender_grid_panel_from_context(
        world,
        emit,
        panel_query_root,
        &editor_context,
        data_renderer,
    );
    rerender_pose_panel(world, emit, panel_query_root, data_renderer);
    sync_editor_settings_panel_selection(world, emit, panel_query_root, &editor_context);
    sync_and_refresh_inspector_panels(
        world,
        emit,
        panel_query_root,
        editor_context_state,
        world_panel_scene_model,
        inspector_workspace_state,
        rendered_inspector_models,
        data_renderer,
    );
}

#[cfg(test)]
mod tests {
    // Keep compatibility behavior covered while responsibilities migrate into editor modules.
    use super::*;
    use crate::engine::ecs::command_queue::CommandQueue;
    use crate::engine::ecs::component::{
        DataComponent, DataValue, EditorComponent, GLTFComponent, PoseCaptureComponent,
        PoseCaptureLibraryComponent, RenderableComponent, SelectionComponent, SelectionEntry,
        SelectionMode, SignalObserverRouterComponent, TextComponent, TransformComponent,
    };
    use crate::engine::ecs::signals::Signal;
    use crate::engine::ecs::system::editor::world_panel::WORLD_PANEL_PAYLOAD_NAME;
    #[test]
    fn editor_selection_event_activates_armature_marker_pose_library_and_rerenders_panel() {
        let mut world = World::default();
        let mut rx = RxWorld::default();
        let mut adapter = EditorInspectorSystemStopgapMmsAdapter::default();
        let editor_root =
            world.add_component_boxed_named("editor_root", Box::new(EditorComponent::new()));
        adapter.editor_context_state = Some(Arc::new(Mutex::new(EditorContextState::default())));
        let runtime_ui_root = adapter
            .workspace_runtime
            .get_or_create_editor_ui_root(&mut world, (0.0, 0.0, 0.0));
        let panel_root = world.add_component_boxed_named(
            "pose_capture_panel_root",
            Box::new(TransformComponent::new()),
        );
        let content_slot =
            world.add_component_boxed_named("content_slot", Box::new(TransformComponent::new()));
        let status = world.add_component_boxed_named(
            "pose_panel_status_value",
            Box::new(TextComponent::new("idle")),
        );
        world.add_child(runtime_ui_root, panel_root).unwrap();
        world.add_child(panel_root, content_slot).unwrap();
        world.add_child(panel_root, status).unwrap();

        let anchor = world.add_component(TransformComponent::new());
        let gltf = world.add_component(GLTFComponent::new("models/event-avatar.glb"));
        let joint = world.add_component_boxed_named("hips", Box::new(TransformComponent::new()));
        let marker = world.add_component_boxed_named(
            "armature_joint_marker",
            Box::new(TransformComponent::new()),
        );
        let marker_renderable = world.add_component(RenderableComponent::cube());
        world.add_child(anchor, gltf).unwrap();
        world.add_child(anchor, joint).unwrap();
        world.add_child(joint, marker).unwrap();
        world.add_child(marker, marker_renderable).unwrap();
        world
            .get_component_by_id_as_mut::<GLTFComponent>(gltf)
            .unwrap()
            .armature_joint_transforms = vec![joint];
        let observer_router = world.add_component(
            SignalObserverRouterComponent::new()
                .with_blacklist(vec!["editor_panel_refresh".to_string()]),
        );
        world.add_child(editor_root, observer_router).unwrap();

        adapter.install_editor_refresh_handlers(&mut rx, editor_root);
        let event = Signal::event(
            editor_root,
            EventSignal::SelectionChanged {
                selection_root: editor_root,
                mode: SelectionMode::Single,
                selected_entries: vec![SelectionEntry {
                    index: None,
                    component: marker,
                }],
                selected_component: Some(marker),
                selected_payload: Some(marker),
            },
        );
        rx.dispatch_event_handlers(&mut world, &event);

        let capture = world
            .children_of(gltf)
            .iter()
            .copied()
            .find(|&id| {
                world
                    .get_component_by_id_as::<PoseCaptureComponent>(id)
                    .is_some()
            })
            .expect("selection should create a capture directly under the glTF");
        assert_eq!(
            world
                .children_of(capture)
                .iter()
                .filter(|&&id| world
                    .get_component_by_id_as::<PoseCaptureLibraryComponent>(id)
                    .is_some())
                .count(),
            1
        );
        let rendered_list = world
            .all_components()
            .find(|&id| {
                world
                    .component_label(id)
                    .is_some_and(|label| label.starts_with("data_renderer_list_"))
            })
            .expect("pose panel should build a rendered list after activation");
        assert!(
            world
                .find_component(rendered_list, "#pose_library_header")
                .is_some(),
            "the rerendered global model should include the activated library"
        );

        rx.dispatch_event_handlers(&mut world, &event);
        assert_eq!(
            world
                .children_of(gltf)
                .iter()
                .filter(|&&id| world
                    .get_component_by_id_as::<PoseCaptureComponent>(id)
                    .is_some())
                .count(),
            1,
            "repeated marker selection must be idempotent"
        );
    }

    #[test]
    fn world_panel_editor_root_target_does_not_attach_gizmo() {
        let mut world = World::default();
        let mut emit = CommandQueue::new();
        let panel_query_root =
            world.add_component_boxed_named("panel_root", Box::new(TransformComponent::new()));
        let selection_root = world.add_component_boxed_named(
            WORLD_PANEL_SELECTION_NAME,
            Box::new(SelectionComponent::new()),
        );
        let row_root =
            world.add_component_boxed_named("item_0", Box::new(TransformComponent::new()));
        let editor_root =
            world.add_component_boxed_named("editor_root", Box::new(EditorComponent::new()));
        let payload = world.add_component_boxed_named(
            WORLD_PANEL_PAYLOAD_NAME,
            Box::new(
                DataComponent::new()
                    .with_entry("target_component", DataValue::Component(editor_root)),
            ),
        );

        let _ = world.add_child(panel_query_root, selection_root);
        let _ = world.add_child(panel_query_root, row_root);
        let _ = world.add_child(row_root, payload);

        if let Some(selection) =
            world.get_component_by_id_as_mut::<SelectionComponent>(selection_root)
        {
            selection.selected_component = Some(row_root);
            selection.selected_payload = Some(payload);
        }

        let editor_context_state = Arc::new(Mutex::new(EditorContextState::default()));

        let world_panel_root = world
            .add_component_boxed_named("world_panel_root", Box::new(TransformComponent::new()));
        let status_wrap = world
            .add_component_boxed_named("save_status_wrap", Box::new(TransformComponent::new()));
        let _ = world.add_child(world_panel_root, status_wrap);

        apply_world_panel_semantic_selection(
            &mut world,
            &mut emit,
            selection_root,
            world_panel_root,
            status_wrap,
            &editor_context_state,
        );

        assert!(
            world
                .find_component(editor_root, "#editor_transform_gizmo")
                .is_none(),
            "editor-root semantic selection should not spawn or attach gizmo",
        );
        assert_eq!(
            world
                .get_component_by_id_as::<EditorComponent>(editor_root)
                .and_then(|editor| editor.selected),
            None,
        );
        assert_eq!(
            editor_context_state
                .lock()
                .expect("editor context mutex poisoned")
                .selected_component,
            Some(editor_root),
        );
    }
}
