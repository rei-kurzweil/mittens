//! A fixed 5 x 4 native grid. Meshes are cached; refreshes reuse every tile.
use super::{
    Control, ControlComponent,
    model::{Model, PAGE_SIZE},
};
use crate::engine::{
    ecs::{
        ComponentId, IntentValue, SignalEmitter, World,
        component::{
            LayoutComponent, OptionComponent, RaycastableComponent, SelectionComponent,
            SelectionEntry, StyleComponent, TextComponent, TransformComponent,
            style::{Display, FlexDirection, SizeDimension as D, TextAlign},
        },
    },
    graphics::RenderAssets,
};
use crate::scripting::host::ui_api::{
    FILE_CARD_SIZE, FileCard, FileIcon, box_node, child, file_card_label, polygon,
};

pub struct View {
    pub selection: ComponentId,
    pub path: ComponentId,
    pub page: ComponentId,
    pub tiles: Vec<FileCard>,
}

fn row(world: &mut World, parent: ComponentId, height: f32) -> ComponentId {
    let (node, style) = box_node(world, Some(parent), "browser_row", 57.0, height);
    let style = world
        .get_component_by_id_as_mut::<StyleComponent>(style)
        .unwrap();
    style.display = Some(Display::Flex);
    style.flex_direction = FlexDirection::Row;
    style.column_gap = 0.6;
    node
}
fn button(
    world: &mut World,
    root: ComponentId,
    name: &str,
    label: &str,
    control: Control,
) -> ComponentId {
    let (node, style) = box_node(world, Some(root), name, 3.5, 2.8);
    let style = world
        .get_component_by_id_as_mut::<StyleComponent>(style)
        .unwrap();
    style.background_color = Some([0.96, 0.73, 0.28, 1.0]);
    style.text_align = TextAlign::Center;
    child(world, node, RaycastableComponent::enabled());
    child(world, node, ControlComponent(control));
    child(world, node, TextComponent::new(label));
    node
}
pub fn build(world: &mut World, assets: &mut RenderAssets) -> Result<(ComponentId, View), String> {
    let root = world.add_component_boxed_named("file_browser", Box::new(TransformComponent::new()));
    let mut style = StyleComponent::default();
    style.display = Some(Display::Flex);
    style.flex_direction = FlexDirection::Column;
    style.row_gap = 0.5;
    style.width = D::GlyphUnits(57.0);
    style.height = D::GlyphUnits(43.0);
    child(world, root, style);
    let mut selection = SelectionComponent::new();
    selection.visual_feedback = false;
    let selection = child(world, root, selection);
    let header = row(world, root, 3.0);
    let up = button(world, header, "browser_up", "", Control::Up);
    let arrow = assets.polygon_mesh(
        "file-browser/up-arrow-v1",
        &[
            [-0.18, -0.7],
            [0.18, -0.7],
            [0.18, 0.05],
            [0.65, 0.05],
            [0.0, 0.75],
            [-0.65, 0.05],
            [-0.18, 0.05],
        ],
    )?;
    polygon(world, up, arrow, [0.12, 0.08, 0.025, 1.0], 0.01);
    let (path_box, _) = box_node(world, Some(header), "browser_path_bar", 52.0, 3.0);
    let path = child(world, path_box, TextComponent::new("Waiting for PC"));
    let icons = FileIcon::new(assets)?;
    let mut tiles = Vec::with_capacity(PAGE_SIZE);
    let mut grid_row = root;
    for index in 0..PAGE_SIZE {
        if index % 5 == 0 {
            grid_row = row(world, root, FILE_CARD_SIZE[1]);
        }
        let card = icons.card(world, Some(grid_row), &format!("browser_tile_{index}"), "");
        child(world, card.owner, ControlComponent(Control::Entry(index)));
        child(world, card.owner, OptionComponent::new());
        tiles.push(card);
    }
    let footer = row(world, root, 2.8);
    button(world, footer, "browser_previous", "<", Control::Previous);
    button(world, footer, "browser_next", ">", Control::Next);
    let (page_box, _) = box_node(world, Some(footer), "browser_page_bar", 48.0, 2.8);
    let page = child(world, page_box, TextComponent::new(""));
    Ok((
        root,
        View {
            selection,
            path,
            page,
            tiles,
        },
    ))
}
fn set_text(world: &World, emit: &mut dyn SignalEmitter, id: ComponentId, text: String) {
    if world
        .get_component_by_id_as::<TextComponent>(id)
        .is_some_and(|old| old.text != text)
    {
        emit.push_intent_now(
            id,
            IntentValue::SetText {
                component_id: id,
                text,
            },
        );
    }
}
pub fn refresh(
    world: &mut World,
    emit: &mut dyn SignalEmitter,
    root: ComponentId,
    model: &Model,
    view: &View,
) {
    set_text(world, emit, view.path, model.path.clone());
    let page = if model.error.is_empty() {
        format!(
            "{} items  /  rows {}-{} of {}",
            model.entries.len(),
            model.page + 1,
            (model.page + 4).min(model.entries.len().div_ceil(5)),
            model.entries.len().div_ceil(5).max(1)
        )
    } else {
        model.error.chars().take(75).collect()
    };
    set_text(world, emit, view.page, page);
    for (slot, tile) in view.tiles.iter().enumerate() {
        let entry = model.entries.get(model.page * 5 + slot);
        let style = world
            .get_component_by_id_as_mut::<StyleComponent>(tile.style)
            .unwrap();
        style.display = Some(if entry.is_some() {
            Display::Block
        } else {
            Display::None
        });
        if let Some(entry) = entry {
            world
                .get_component_by_id_as_mut::<StyleComponent>(tile.style)
                .unwrap()
                .background_color = Some(if model.selected_id == entry.id {
                [0.94, 0.8864, 0.69, 1.0]
            } else {
                [1.0, 0.97, 0.86, 1.0]
            });
            let label = file_card_label(&entry.name, entry.kind == "directory");
            set_text(world, emit, tile.text, label);
            let rgba = if entry.kind == "directory" {
                [0.95, 0.65, 0.18, 1.0]
            } else {
                [1.0, 0.89, 0.57, 1.0]
            };
            emit.push_intent_now(
                tile.color,
                IntentValue::SetColor {
                    component_id: tile.color,
                    rgba,
                },
            );
        }
    }
    let selected = model
        .entries
        .iter()
        .enumerate()
        .find(|(_, entry)| entry.id == model.selected_id)
        .and_then(|(index, _)| {
            index
                .checked_sub(model.page * 5)
                .filter(|&slot| slot < PAGE_SIZE)
                .map(|slot| SelectionEntry {
                    index: Some(index),
                    component: view.tiles[slot].owner,
                })
        });
    if let Some(selection) = world.get_component_by_id_as_mut::<SelectionComponent>(view.selection)
    {
        if let Some(entry) = selected {
            selection.select_entry(entry);
        } else {
            selection.clear();
        }
    }
    let mut ancestor = Some(root);
    while let Some(id) = ancestor {
        if let Some(layout) = world.get_component_by_id_as_mut::<LayoutComponent>(id) {
            layout.mark_dirty();
            break;
        }
        ancestor = world.parent_of(id);
    }
}
