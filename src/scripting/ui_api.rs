//! Native UI geometry and layout factories for MMS and engine widgets.
use super::MittensHost;
use crate::engine::{
    ecs::{
        ComponentId, World,
        component::{
            ColorComponent, Component, RaycastableComponent, RenderableComponent, StyleComponent,
            TextComponent, TransformComponent,
            style::{Display, SizeDimension as D, TextAlign, VerticalAlign, WordWrapMode},
        },
    },
    graphics::{
        RenderAssets,
        primitives::{CpuMeshHandle, MaterialHandle},
    },
};
use crate::scripting::runtime_config::{MittensApi as Api, MittensBinding};
use meow_meow_script as mms;

pub(crate) const FILE_CARD_SIZE: [f32; 2] = [10.8, 8.3];

pub(crate) fn register(builder: &mut mms::RuntimeSpecBuilder<MittensBinding>) {
    use mms::ValueType as T;
    builder.namespace("UI", |ui| {
        for (name, api, args, output) in [
            ("file_card", Api::UiFileCard, vec![T::String], T::Component),
            ("file_card_size", Api::UiFileCardSize, vec![], T::Array),
            (
                "file_card_grid",
                Api::UiFileCardGrid,
                vec![T::F32, T::F32, T::I32],
                T::Array,
            ),
        ] {
            ui.api(
                name,
                mms::ValueSignature::new(args, output),
                MittensBinding::Api(api),
            );
        }
    });
}

pub(super) fn supports(api: Api) -> bool {
    matches!(
        api,
        Api::UiFileCard | Api::UiFileCardSize | Api::UiFileCardGrid
    )
}

pub(super) fn invoke(
    host: &mut MittensHost<'_, '_>,
    api: Api,
    args: Vec<mms::TransportValue>,
) -> Result<mms::HostResponse, mms::HostError> {
    use mms::{HostResponse as R, TransportValue as V};
    let pair = |xy: [f32; 2]| V::Array(xy.map(|n| V::Number(f64::from(n))).into());
    match (api, args.as_slice()) {
        (Api::UiFileCard, [V::String(label)]) => {
            let error = |reason| mms::HostError::failure("UI.file_card", reason);
            let assets = host
                .render_assets
                .as_deref_mut()
                .ok_or_else(|| error("render assets unavailable".into()))?;
            let icon = FileIcon::new(assets).map_err(error)?;
            let card = icon.card(
                host.world,
                None,
                "ui_file_card",
                &file_card_label(label, false),
            );
            Ok(R::Component {
                handle: MittensHost::component_handle(card.owner),
                component_type: "Transform".into(),
            })
        }
        (Api::UiFileCardSize, []) => Ok(R::Transport(pair(FILE_CARD_SIZE))),
        (Api::UiFileCardGrid, [V::Number(width), V::Number(gap), V::Number(count)])
            if (f64::from(FILE_CARD_SIZE[0])..=10_000.0).contains(width)
                && (0.0..=10_000.0).contains(gap)
                && (0.0..=1024.0).contains(count)
                && count.fract() == 0.0 =>
        {
            let positions = file_card_grid(*width as f32, *gap as f32, *count as usize);
            Ok(R::Transport(V::Array(positions.map(pair).collect())))
        }
        _ => Err(mms::HostError::failure(
            "UI",
            "invalid file card or grid arguments",
        )),
    }
}

/// Centers in glyph units, measured right and down from the grid's top-left.
fn file_card_grid(width: f32, gap: f32, count: usize) -> impl Iterator<Item = [f32; 2]> {
    let [w, h] = FILE_CARD_SIZE;
    let columns = ((width + gap) / (w + gap)).floor().max(1.0) as usize;
    let (first_x, step_x) = if columns == 1 {
        (width * 0.5, 0.0)
    } else {
        (w * 0.5, (width - w) / (columns - 1) as f32)
    };
    (0..count).map(move |index| {
        [
            first_x + (index % columns) as f32 * step_x,
            h * 0.5 + (index / columns) as f32 * (h + gap),
        ]
    })
}

pub(crate) struct FileCard {
    pub owner: ComponentId,
    pub style: ComponentId,
    pub text: ComponentId,
    pub color: ComponentId,
}

pub(crate) struct FileIcon {
    page: CpuMeshHandle,
    shadow: CpuMeshHandle,
    fold: CpuMeshHandle,
}

impl FileIcon {
    pub(crate) fn new(assets: &mut RenderAssets) -> Result<Self, String> {
        let page_mesh = assets.polygon_mesh(
            "file-browser/page-v1",
            &[
                [-1.45, -1.8],
                [1.45, -1.8],
                [1.45, 0.8],
                [0.45, 1.8],
                [-1.45, 1.8],
            ],
        )?;
        let shadow_mesh = assets.polygon_mesh(
            "file-browser/fold-shadow-v1",
            &[[0.35, 0.60], [1.45, 0.60], [0.35, 1.8]],
        )?;
        let fold_mesh = assets.polygon_mesh(
            "file-browser/fold-v1",
            &[[0.45, 0.8], [1.45, 0.8], [0.45, 1.8]],
        )?;
        Ok(Self {
            page: page_mesh,
            shadow: shadow_mesh,
            fold: fold_mesh,
        })
    }

    pub(crate) fn card(
        &self,
        world: &mut World,
        parent: Option<ComponentId>,
        name: &str,
        label: &str,
    ) -> FileCard {
        let (tile, style) = box_node(world, parent, name, FILE_CARD_SIZE[0], FILE_CARD_SIZE[1]);
        child(world, tile, RaycastableComponent::enabled());
        world
            .get_component_by_id_as_mut::<StyleComponent>(style)
            .unwrap()
            .background_color = Some([1.0, 0.97, 0.86, 1.0]);
        let (icon, icon_style) = box_node(
            world,
            Some(tile),
            "browser_page_icon",
            FILE_CARD_SIZE[0],
            4.7,
        );
        let icon_style = world
            .get_component_by_id_as_mut::<StyleComponent>(icon_style)
            .unwrap();
        icon_style.text_align = TextAlign::Center;
        icon_style.vertical_align = VerticalAlign::Middle;
        let graphic = child(world, icon, TransformComponent::new());
        let color = polygon(world, graphic, self.page, [1.0, 0.89, 0.57, 1.0], 0.01);
        polygon(world, graphic, self.shadow, [0.64, 0.43, 0.12, 1.0], 0.02);
        polygon(world, graphic, self.fold, [1.0, 0.98, 0.84, 1.0], 0.03);
        let (title, title_style) = box_node(
            world,
            Some(tile),
            "browser_filename_box",
            FILE_CARD_SIZE[0],
            3.3,
        );
        let style_ref = world
            .get_component_by_id_as_mut::<StyleComponent>(title_style)
            .unwrap();
        style_ref.font_size = D::GlyphUnits(1.0);
        style_ref.text_align = TextAlign::Center;
        style_ref.word_wrap = Some(WordWrapMode::BreakWord);
        let text = child(world, title, TextComponent::with_wrap(label, 10));
        FileCard {
            owner: tile,
            style,
            text,
            color,
        }
    }
}

pub(crate) fn child<T: Component>(world: &mut World, parent: ComponentId, value: T) -> ComponentId {
    let id = world.add_component(value);
    world.add_child(parent, id).unwrap();
    id
}
pub(crate) fn box_node(
    world: &mut World,
    parent: Option<ComponentId>,
    name: &str,
    w: f32,
    h: f32,
) -> (ComponentId, ComponentId) {
    let node = world.add_component_boxed_named(name, Box::new(TransformComponent::new()));
    if let Some(parent) = parent {
        world.add_child(parent, node).unwrap();
    }
    let mut style = StyleComponent::default();
    style.display = Some(Display::Block);
    style.width = D::GlyphUnits(w);
    style.height = D::GlyphUnits(h);
    let style = child(world, node, style);
    (node, style)
}
pub(crate) fn polygon(
    world: &mut World,
    root: ComponentId,
    mesh: CpuMeshHandle,
    color: [f32; 4],
    z: f32,
) -> ComponentId {
    let node = child(
        world,
        root,
        TransformComponent::new().with_position(0.0, 0.0, z),
    );
    // The enclosing MMS shell supplies its generic custom material.
    let renderable = child(
        world,
        node,
        RenderableComponent::from_cpu_mesh_handle(mesh, MaterialHandle::TOON_MESH),
    );
    child(world, renderable, ColorComponent { rgba: color })
}
// Prefer filename separators, then split long words. The three-line tile title
// remains bounded while preserving the original name's visible characters.
pub(crate) fn file_card_label(name: &str, directory: bool) -> String {
    let mut remaining: Vec<char> = name.chars().collect();
    if directory {
        remaining.push('/');
    }
    let mut result = String::new();
    for line in 0..3 {
        if remaining.is_empty() {
            break;
        }
        if line > 0 {
            result.push('\n');
        }
        if remaining.len() <= 10 {
            result.extend(remaining.drain(..));
            break;
        }
        if line == 2 {
            result.extend(remaining.drain(..7));
            result.push_str("...");
            break;
        }
        let split = remaining[..10]
            .iter()
            .rposition(|ch| matches!(ch, '-' | '_' | ' ' | '.'))
            .map(|index| index + 1)
            .filter(|&index| index >= 4)
            .unwrap_or(10);
        result.extend(remaining.drain(..split));
    }
    result
}
