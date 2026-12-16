use crate::engine::ecs::ComponentId;
use crate::engine::ecs::World;
use crate::engine::ecs::component::material::{
    MaterialBaseComponent, MaterialComponent, MaterialDefinitionComponent,
};
use crate::engine::ecs::component::{
    ColorComponent, EmissiveComponent, OpacityComponent, RaycastableComponent, RenderableComponent,
    SerializeComponent, TextComponent, TextInputComponent, TextInputGlyphHitComponent,
    TextShadowComponent, TextureComponent, TextureFilteringComponent, TransformComponent,
    TransparentCutoutComponent, UVComponent,
};
use crate::engine::ecs::{EventSignal, IntentValue};
use crate::engine::graphics::TextureFiltering;
use crate::engine::graphics::VisualWorld;
#[derive(Debug, Default)]
pub struct TextSystem {
    /// The SDF font material every whole-text run shares (through its
    /// renderable's material scope): one material instance for all default
    /// SDF text, so equal texts' runs batch. Made on first use.
    shared_sdf: Option<ComponentId>,
}

pub(crate) const OWNED_TEXT_BLOCK_LABEL: &str = "__text_block";
pub(crate) const SDF_MATERIAL_LABEL: &str = "__sdf_font_material";
const SHARED_SDF_LABEL: &str = "__sdf_font_material_shared";

impl TextSystem {
    /// Return the stable, generated transform which owns this Text's glyph roots.
    pub(crate) fn owned_text_block(world: &World, text: ComponentId) -> Option<ComponentId> {
        world.children_of(text).iter().copied().find(|&child| {
            world.component_label(child) == Some(OWNED_TEXT_BLOCK_LABEL)
                && world
                    .get_component_by_id_as::<TransformComponent>(child)
                    .is_some()
        })
    }

    pub(crate) fn invalidate_layout_for_text_change(
        world: &mut World,
        text: ComponentId,
        columns_changed: bool,
    ) {
        use crate::engine::ecs::component::{LayoutComponent, RendererStatsComponent};

        let parent = world.parent_of(text);
        let stats_width_changed = columns_changed
            && parent.is_some_and(|id| {
                world
                    .get_component_by_id_as::<RendererStatsComponent>(id)
                    .is_some()
            });
        let text_input_owned = std::iter::successors(parent, |&id| world.parent_of(id)).any(|id| {
            world
                .get_component_by_id_as::<TextInputComponent>(id)
                .is_some()
        });
        if stats_width_changed || text_input_owned {
            let mut current = parent;
            while let Some(id) = current {
                if let Some(layout) = world.get_component_by_id_as_mut::<LayoutComponent>(id) {
                    layout.mark_dirty();
                }
                current = world.parent_of(id);
            }
        }
    }

    fn ensure_owned_text_block(world: &mut World, text: ComponentId) -> ComponentId {
        if let Some(block) = Self::owned_text_block(world, text) {
            return block;
        }

        let block = world
            .add_component_boxed_named(OWNED_TEXT_BLOCK_LABEL, Box::new(TransformComponent::new()));
        let serialize = world.add_component(SerializeComponent::off());
        let _ = world.add_child(block, serialize);
        let _ = world.add_child(text, block);
        block
    }
}

#[derive(Debug, Clone, Copy)]
struct WordWrapState {
    col: usize,
    row: usize,
    /// Maximum column reached on any line (used for background width).
    max_col: usize,
    line_count: usize,
    last_wrap_allowed: bool,
    wrap_at: usize,
    word_wrap: bool,
    font_size: f32,
}
impl WordWrapState {
    const TAB_WIDTH: usize = 4;
    fn new(wrap_at: usize, word_wrap: bool, font_size: f32) -> Self {
        Self {
            col: 0,
            row: 0,
            max_col: 0,
            line_count: 0,
            last_wrap_allowed: false,
            wrap_at,
            word_wrap,
            font_size,
        }
    }
    fn newline(&mut self) {
        self.max_col = self.max_col.max(self.col);
        self.row += 1;
        self.col = 0;
        self.line_count = 0;
        self.last_wrap_allowed = false;
    }
    fn apply_wrap_if_needed(&mut self) {
        if self.wrap_at == 0 || self.line_count < self.wrap_at {
            return;
        }
        // Word-wrap mode: only wrap if we previously encountered a wrap token.
        // Otherwise keep going to avoid breaking words.
        let should_wrap = if self.word_wrap {
            self.last_wrap_allowed && self.col > 0
        } else {
            true
        };
        if should_wrap {
            self.max_col = self.max_col.max(self.col);
            self.row += 1;
            self.col = 0;
            self.line_count = 0;
        }
    }
    fn cursor_pos(&self) -> (f32, f32) {
        // The text wrapper origin is the top-left of the text block. Glyph
        // quads remain center-origin'd inside that wrapper, so each glyph
        // center sits half a cell inward from the block origin.
        (
            (self.col as f32 + 0.5) * self.font_size,
            -((self.row as f32 + 0.5) * self.font_size),
        )
    }
    fn advance_space(&mut self, i: usize, wrap_allowed_after: &[bool]) {
        self.col += 1;
        self.line_count += 1;
        self.last_wrap_allowed = wrap_allowed_after.get(i).copied().unwrap_or(false);
    }
    fn advance_tab(&mut self, i: usize, wrap_allowed_after: &[bool]) {
        self.col += Self::TAB_WIDTH;
        self.line_count += Self::TAB_WIDTH;
        self.last_wrap_allowed = wrap_allowed_after.get(i).copied().unwrap_or(false);
    }
    fn advance_glyph(&mut self, i: usize, wrap_allowed_after: &[bool]) {
        self.col += 1;
        self.line_count += 1;
        self.last_wrap_allowed = wrap_allowed_after.get(i).copied().unwrap_or(false);
    }
    /// Word-wrap look-ahead. Called before each non-space glyph at index `i`
    /// with the length of the unbreakable run starting at `i` (number of
    /// chars until the next wrap-allowed position or end-of-text).
    ///
    /// If the upcoming word wouldn't fit on the current line and we just
    /// passed a wrap opportunity, wrap *now* — `apply_wrap_if_needed` only
    /// catches the overflow after it has already happened, which leaves the
    /// trailing word sticking past the container.
    fn apply_word_wrap_lookahead(&mut self, next_word_len: usize) {
        if !self.word_wrap || self.wrap_at == 0 || self.col == 0 {
            return;
        }
        if !self.last_wrap_allowed {
            return;
        }
        if self.col + next_word_len > self.wrap_at {
            self.max_col = self.max_col.max(self.col);
            self.row += 1;
            self.col = 0;
            self.line_count = 0;
            self.last_wrap_allowed = false;
        }
    }
}
/// For each index `i`, the number of chars from `i` until (and not
/// including) the next wrap-allowed position, or `chars.len() - i` if no
/// further break exists. This is the "word length" the look-ahead checks
/// against `wrap_at` to decide whether to break at the preceding space.
fn compute_word_run_len(wrap_allowed_after: &[bool]) -> Vec<usize> {
    let n = wrap_allowed_after.len();
    let mut out = vec![0; n];
    let mut run = 0usize;
    for i in (0..n).rev() {
        if wrap_allowed_after[i] {
            run = 0;
        } else {
            run += 1;
        }
        out[i] = run;
    }
    out
}
#[derive(Debug, Clone, Copy)]
enum TextLayoutEvent {
    BeforeChar {
        index: usize,
        ch: char,
        state: WordWrapState,
    },
}
#[derive(Debug, Clone, Copy)]
pub struct SpawnedGlyph {
    pub transform: ComponentId,
    pub renderable: ComponentId,
    /// The glyph's UVComponent; for a whole-text run, its MeshComponent.
    pub uv: ComponentId,
    pub texture: ComponentId,
}
impl TextSystem {
    pub(crate) fn on_parent_changed(
        world: &mut World,
        emit: &mut dyn crate::engine::ecs::SignalEmitter,
        env: &crate::engine::ecs::Signal,
    ) {
        let Some(EventSignal::ParentChanged {
            child, new_parent, ..
        }) = env.event.as_ref()
        else {
            return;
        };
        // Only care about style nodes being attached directly under a TextComponent root.
        let Some(parent) = *new_parent else {
            return;
        };
        if world
            .get_component_by_id_as::<TextComponent>(parent)
            .is_none()
        {
            return;
        }
        // Late-attached ColorComponent: trigger re-registration so existing glyph renderables
        // update immediately.
        if world
            .get_component_by_id_as::<ColorComponent>(*child)
            .is_some()
        {
            emit.push_intent_now(
                *child,
                IntentValue::RegisterColor {
                    component_id: *child,
                },
            );
        }
    }
    fn spawn_glyph_quad(
        world: &mut World,
        parent: ComponentId,
        uvs: Vec<[f32; 2]>,
        texture_uri: &str,
        filtering: Option<TextureFiltering>,
        emissive: Option<bool>,
        raycastable: Option<RaycastableComponent>,
        color_override: Option<[f32; 4]>,
    ) -> (ComponentId, ComponentId, ComponentId) {
        // Optional color override: insert a ColorComponent above the renderable.
        let renderable_parent = if let Some(rgba) = color_override {
            let c_id = world.add_component(ColorComponent { rgba });
            let _ = world.add_child(parent, c_id);
            c_id
        } else {
            parent
        };
        let r_id = world.add_component(RenderableComponent::square());
        let _ = world.add_child(renderable_parent, r_id);
        if let Some(rc) = raycastable {
            let rc_id = world.add_component(rc);
            let _ = world.add_child(r_id, rc_id);
        }
        let uv_id = world.add_component(UVComponent { uvs });
        let _ = world.add_child(r_id, uv_id);
        let tex_id = world.add_component(TextureComponent::with_uri(texture_uri.to_string()));
        let _ = world.add_child(r_id, tex_id);
        if let Some(filtering) = filtering {
            let f_id = world.add_component(TextureFilteringComponent::new(filtering));
            let _ = world.add_child(r_id, f_id);
        }
        if let Some(enabled) = emissive {
            let e_id = world.add_component(EmissiveComponent::new(if enabled { 1.0 } else { 0.0 }));
            let _ = world.add_child(r_id, e_id);
        }
        (r_id, uv_id, tex_id)
    }
    fn walk_text_layout<F>(
        text: &str,
        wrap_at: usize,
        word_wrap: bool,
        word_wrap_tokens: &[String],
        font_size: f32,
        mut callback: F,
    ) -> WordWrapState
    where
        F: FnMut(TextLayoutEvent) -> bool,
    {
        let chars: Vec<char> = text.chars().collect();
        let wrap_allowed_after = compute_wrap_allowed_after(&chars, word_wrap_tokens);
        let word_run_len = compute_word_run_len(&wrap_allowed_after);
        let mut state = WordWrapState::new(wrap_at, word_wrap, font_size);
        for (i, ch) in chars.iter().copied().enumerate() {
            if ch == '\n' {
                if !callback(TextLayoutEvent::BeforeChar {
                    index: i,
                    ch,
                    state,
                }) {
                    break;
                }
                state.newline();
                continue;
            }
            state.apply_wrap_if_needed();
            if ch == ' ' {
                if !callback(TextLayoutEvent::BeforeChar {
                    index: i,
                    ch,
                    state,
                }) {
                    break;
                }
                state.advance_space(i, &wrap_allowed_after);
                continue;
            }
            if ch == '\t' {
                if !callback(TextLayoutEvent::BeforeChar {
                    index: i,
                    ch,
                    state,
                }) {
                    break;
                }
                state.advance_tab(i, &wrap_allowed_after);
                continue;
            }
            state.apply_word_wrap_lookahead(word_run_len.get(i).copied().unwrap_or(1));
            if !callback(TextLayoutEvent::BeforeChar {
                index: i,
                ch,
                state,
            }) {
                break;
            }
            state.advance_glyph(i, &wrap_allowed_after);
        }
        state.max_col = state.max_col.max(state.col);
        state
    }
    pub fn register_text(
        &mut self,
        world: &mut World,
        _visuals: &mut VisualWorld,
        component: ComponentId,
    ) -> Vec<SpawnedGlyph> {
        let Some(text_comp) = world.get_component_by_id_as::<TextComponent>(component) else {
            return Vec::new();
        };
        if text_comp.is_built() {
            return Vec::new();
        }
        let text = text_comp.text.clone();
        let separate_glyphs = text_comp.separate_glyphs;
        let wrap_at = text_comp.wrap_at;
        let font_size = text_comp.font_size;
        let word_wrap = text_comp.word_wrap;
        let word_wrap_tokens = text_comp.word_wrap_tokens.clone();
        let sdf = text_comp.sdf;
        let font_override = world.children_of(component).iter().find_map(|&child| {
            world
                .get_component_by_id_as::<TextureComponent>(child)
                .and_then(TextureComponent::uri)
        });
        let sdf = sdf.unwrap_or_else(|| has_sdf_atlas(font_override));
        let inherited_font_texture_uri = font_texture_uri(font_override, sdf);
        // If the TextComponent has an immediate TextureFilteringComponent child,
        // propagate it to all glyph renderables we spawn.
        let inherited_filtering = world.children_of(component).iter().find_map(|&ch| {
            world
                .get_component_by_id_as::<TextureFilteringComponent>(ch)
                .map(|c| c.filtering)
        });
        // Also allow styling at the TextComponent root: immediate Emissive children.
        // (Color is now inherited by renderables from ancestors; no per-glyph ColorComponent needed.)
        let inherited_emissive = world.children_of(component).iter().find_map(|&ch| {
            world
                .get_component_by_id_as::<EmissiveComponent>(ch)
                .map(|e| e.intensity > 0.0)
        });
        // Raycasting is explicit opt-in. For text, allow toggling at the TextComponent root by
        // attaching an immediate RaycastableComponent child; this is propagated to all glyphs.
        // The full component is copied so that PointerEvents (click_only, drag_only, etc.) is preserved.
        let inherited_raycastable = world.children_of(component).iter().find_map(|&ch| {
            world
                .get_component_by_id_as::<RaycastableComponent>(ch)
                .copied()
                .filter(|r| r.enable)
        });
        // Optional per-glyph shadow pass.
        // Requested topology: TextShadowComponent is parented to the TextComponent.
        let shadow: Option<TextShadowComponent> =
            world.children_of(component).iter().find_map(|&ch| {
                world
                    .get_component_by_id_as::<TextShadowComponent>(ch)
                    .copied()
            });
        // Mark built immediately to avoid re-entrancy/double-build.
        if let Some(text_comp) = world.get_component_by_id_as_mut::<TextComponent>(component) {
            text_comp.mark_built();
        }
        let text_block = Self::ensure_owned_text_block(world, component);
        let text_input_root = {
            let mut cur = world.parent_of(component);
            let mut found = None;
            while let Some(node) = cur {
                if world
                    .get_component_by_id_as::<TextInputComponent>(node)
                    .is_some()
                {
                    found = Some(node);
                    break;
                }
                cur = world.parent_of(node);
            }
            found
        };
        // One mesh for the whole text unless glyphs are wanted one by one
        // (separate_glyphs, text inputs) or the deprecated shadow asks for
        // per-glyph copies.
        if !separate_glyphs && text_input_root.is_none() && shadow.is_none() {
            // No material of its own: SDF runs share one (material_scope).
            configure_sdf_material(world, text_block, false);
            let material_scope = sdf.then(|| self.shared_sdf_material(world));
            return Self::spawn_glyph_run(
                world,
                text_block,
                &text,
                wrap_at,
                word_wrap,
                &word_wrap_tokens,
                font_size,
                sdf,
                &inherited_font_texture_uri,
                inherited_filtering,
                inherited_emissive,
                inherited_raycastable,
                material_scope,
            )
            .into_iter()
            .collect();
        }
        configure_sdf_material(world, text_block, sdf);
        let mut spawned = Vec::new();
        let is_text_input = text_input_root.is_some();
        let _ = Self::walk_text_layout(
            &text,
            wrap_at,
            word_wrap,
            &word_wrap_tokens,
            font_size,
            |event| {
                let TextLayoutEvent::BeforeChar {
                    index: i,
                    ch,
                    state,
                } = event;
                if ch == ' ' || ch == '\t' {
                    if !is_text_input {
                        return true;
                    }
                    let (x, y) = state.cursor_pos();
                    let width = if ch == '\t' {
                        font_size * WordWrapState::TAB_WIDTH as f32
                    } else {
                        font_size
                    };
                    let t = TransformComponent::new()
                        .with_position(x, y, 0.0)
                        .with_scale(width, font_size, 1.0);
                    let t_id = world.add_component(t);
                    let _ = world.add_child(text_block, t_id);
                    let t_serialize = world.add_component(SerializeComponent::off());
                    let _ = world.add_child(t_id, t_serialize);
                    let color = world.add_component(ColorComponent {
                        rgba: [0.0, 0.0, 0.0, 0.0],
                    });
                    let _ = world.add_child(t_id, color);
                    let r_id = world.add_component(RenderableComponent::square());
                    let _ = world.add_child(color, r_id);
                    if let Some(rc) = inherited_raycastable {
                        let rc_id = world.add_component(rc);
                        let _ = world.add_child(r_id, rc_id);
                    }
                    let opacity = world.add_component(OpacityComponent::new().with_opacity(0.0));
                    let _ = world.add_child(r_id, opacity);
                    let hit = world.add_component(TextInputGlyphHitComponent {
                        text_input_root: text_input_root.unwrap(),
                        text_target: component,
                        char_index: i,
                    });
                    let _ = world.add_child(r_id, hit);
                    return true;
                }
                if ch == '\n' {
                    return true;
                }
                let (x, y) = state.cursor_pos();
                let t = TransformComponent::new()
                    .with_position(x, y, 0.0)
                    .with_scale(font_size, font_size, 1.0);
                let t_id = world.add_component(t);
                let _ = world.add_child(text_block, t_id);
                let t_serialize = world.add_component(SerializeComponent::off());
                let _ = world.add_child(t_id, t_serialize);
                let glyph_uvs = uvs_for_glyph(ch, sdf);
                let (r_id, uv_id, tex_id) = Self::spawn_glyph_quad(
                    world,
                    t_id,
                    glyph_uvs.clone(),
                    &inherited_font_texture_uri,
                    inherited_filtering,
                    inherited_emissive,
                    inherited_raycastable,
                    None,
                );
                if let Some(text_input_root) = text_input_root {
                    let hit = world.add_component(TextInputGlyphHitComponent {
                        text_input_root,
                        text_target: component,
                        char_index: i,
                    });
                    let _ = world.add_child(r_id, hit);
                }
                if let Some(shadow) = shadow {
                    let z_back = -shadow.offset[2].abs();
                    let mut spawn_shadow = |scale: f32, z: f32| {
                        let ot = TransformComponent::new()
                            .with_position(shadow.offset[0], shadow.offset[1], z)
                            .with_scale(scale, scale, 1.0);
                        let ot_id = world.add_component(ot);
                        let _ = world.add_child(t_id, ot_id);
                        let ot_serialize = world.add_component(SerializeComponent::off());
                        let _ = world.add_child(ot_id, ot_serialize);
                        // Shadow quad: no raycasting by default.
                        let _ = Self::spawn_glyph_quad(
                            world,
                            ot_id,
                            glyph_uvs.clone(),
                            &inherited_font_texture_uri,
                            inherited_filtering,
                            inherited_emissive,
                            None,
                            Some(shadow.rgba),
                        );
                    };
                    // If the shadow is expanded (>1.0), spawn two shadow glyphs.
                    if shadow.scale > 1.0 {
                        spawn_shadow(1.0 / (shadow.scale * 1.3), z_back);
                        spawn_shadow(shadow.scale, z_back * 2.0);
                    } else {
                        spawn_shadow(shadow.scale, z_back);
                    }
                }
                spawned.push(SpawnedGlyph {
                    transform: t_id,
                    renderable: r_id,
                    uv: uv_id,
                    texture: tex_id,
                });
                true
            },
        );
        spawned
    }
    /// The SDF font material shared by every whole-text run: one engine-made
    /// holder (not saved with the scene), made again if a scene reset took it.
    fn shared_sdf_material(&mut self, world: &mut World) -> ComponentId {
        if let Some(holder) = self
            .shared_sdf
            .filter(|&holder| world.component_label(holder) == Some(SHARED_SDF_LABEL))
        {
            return holder;
        }
        let holder =
            world.add_component_boxed_named(SHARED_SDF_LABEL, Box::new(TransformComponent::new()));
        let serialize = world.add_component(SerializeComponent::off());
        let _ = world.add_child(holder, serialize);
        configure_sdf_material(world, holder, true);
        self.shared_sdf = Some(holder);
        holder
    }

    /// The whole text as one renderable drawing a shared glyph-run mesh
    /// (graphics/glyph_runs.rs): the glyphs laid out as for separate glyphs,
    /// in unit space under a transform scaled by the font size, so equal
    /// texts at any size share the mesh. None for text with no visible glyph.
    #[allow(clippy::too_many_arguments)]
    fn spawn_glyph_run(
        world: &mut World,
        text_block: ComponentId,
        text: &str,
        wrap_at: usize,
        word_wrap: bool,
        word_wrap_tokens: &[String],
        font_size: f32,
        sdf: bool,
        texture_uri: &str,
        filtering: Option<TextureFiltering>,
        emissive: Option<bool>,
        raycastable: Option<RaycastableComponent>,
        material_scope: Option<ComponentId>,
    ) -> Option<SpawnedGlyph> {
        use crate::engine::ecs::component::MeshComponent;
        use crate::engine::graphics::glyph_runs::{self, GlyphQuad};
        let scale = if font_size.abs() > f32::EPSILON { font_size } else { 1.0 };
        let mut quads = Vec::new();
        let _ = Self::walk_text_layout(text, wrap_at, word_wrap, word_wrap_tokens, font_size, |event| {
            let TextLayoutEvent::BeforeChar { ch, state, .. } = event;
            if ch == ' ' || ch == '\t' || ch == '\n' {
                return true;
            }
            let (x, y) = state.cursor_pos();
            let uvs = uvs_for_glyph(ch, sdf);
            quads.push(GlyphQuad {
                center: [x / scale, y / scale],
                uvs: [uvs[0], uvs[1], uvs[2], uvs[3]],
            });
            true
        });
        if quads.is_empty() {
            return None;
        }
        // Each quad is a unit square around its center at z 0, so the run's
        // bounds are known now. The mesh is built only when rendering flushes,
        // and until then anything caching bounds (raycastable registration)
        // would take the placeholder square's instead.
        let mut min = [f32::MAX; 2];
        let mut max = [f32::MIN; 2];
        for quad in &quads {
            for axis in 0..2 {
                min[axis] = min[axis].min(quad.center[axis] - 0.5);
                max[axis] = max[axis].max(quad.center[axis] + 0.5);
            }
        }
        let local = crate::engine::graphics::bounds::Aabb {
            min: [min[0], min[1], 0.0],
            max: [max[0], max[1], 0.0],
        };
        let key = glyph_runs::key_for(texture_uri, &quads);
        glyph_runs::submit(key.clone(), quads);

        let t_id = world.add_component(TransformComponent::new().with_scale(scale, scale, 1.0));
        let _ = world.add_child(text_block, t_id);
        let t_serialize = world.add_component(SerializeComponent::off());
        let _ = world.add_child(t_id, t_serialize);
        let mut renderable = RenderableComponent::square();
        renderable.material_scope = material_scope;
        let r_id = world.add_component(renderable);
        let _ = world.add_child(t_id, r_id);
        let mesh_id = world.add_component(MeshComponent::new(key));
        let _ = world.add_child(r_id, mesh_id);
        let bounds_id = world.add_component(crate::engine::ecs::component::BoundsComponent::new(local));
        let _ = world.add_child(r_id, bounds_id);
        if let Some(rc) = raycastable {
            let rc_id = world.add_component(rc);
            let _ = world.add_child(r_id, rc_id);
        }
        let tex_id = world.add_component(TextureComponent::with_uri(texture_uri.to_string()));
        let _ = world.add_child(r_id, tex_id);
        if let Some(filtering) = filtering {
            let f_id = world.add_component(TextureFilteringComponent::new(filtering));
            let _ = world.add_child(r_id, f_id);
        }
        if let Some(enabled) = emissive {
            let e_id = world.add_component(EmissiveComponent::new(if enabled { 1.0 } else { 0.0 }));
            let _ = world.add_child(r_id, e_id);
        }
        Some(SpawnedGlyph {
            transform: t_id,
            renderable: r_id,
            uv: mesh_id,
            texture: tex_id,
        })
    }

    /// Pure text measurement — runs wrap logic without spawning any glyphs.
    ///
    /// Returns `(width_gu, height_gu)` in glyph units after applying font size.
    ///
    /// `wrap_at = 0` disables wrapping.
    pub fn measure(
        text: &str,
        wrap_at: usize,
        word_wrap: bool,
        word_wrap_tokens: &[String],
        font_size: f32,
    ) -> (f32, f32) {
        let state = Self::walk_text_layout(
            text,
            wrap_at,
            word_wrap,
            word_wrap_tokens,
            font_size,
            |_| true,
        );
        (
            state.max_col as f32 * font_size,
            (state.row + 1) as f32 * font_size,
        )
    }
    pub fn layout_position_for_index(
        text: &str,
        index: usize,
        wrap_at: usize,
        word_wrap: bool,
        word_wrap_tokens: &[String],
        font_size: f32,
    ) -> (f32, f32) {
        let mut result = None;
        let state = Self::walk_text_layout(
            text,
            wrap_at,
            word_wrap,
            word_wrap_tokens,
            font_size,
            |event| match event {
                TextLayoutEvent::BeforeChar {
                    index: i, state, ..
                } if i == index => {
                    result = Some(state.cursor_pos());
                    false
                }
                _ => true,
            },
        );
        result.unwrap_or_else(|| state.cursor_pos())
    }
    pub fn caret_local_position(
        text: &str,
        caret: usize,
        wrap_at: usize,
        word_wrap: bool,
        word_wrap_tokens: &[String],
        font_size: f32,
    ) -> (f32, f32) {
        Self::layout_position_for_index(
            text,
            caret,
            wrap_at,
            word_wrap,
            word_wrap_tokens,
            font_size,
        )
    }
}
fn compute_wrap_allowed_after(chars: &[char], tokens: &[String]) -> Vec<bool> {
    let mut wrap_allowed_after: Vec<bool> = vec![false; chars.len()];
    // Always treat space/tab as wrap opportunities.
    for (i, &ch) in chars.iter().enumerate() {
        if ch == ' ' || ch == '\t' {
            wrap_allowed_after[i] = true;
        }
    }
    for tok in tokens {
        if tok.is_empty() {
            continue;
        }
        // Skip whitespace here; already handled above.
        if tok == " " || tok == "\t" {
            continue;
        }
        let tok_chars: Vec<char> = tok.chars().collect();
        if tok_chars.is_empty() {
            continue;
        }
        if tok_chars.len() > chars.len() {
            continue;
        }
        for start in 0..=(chars.len() - tok_chars.len()) {
            let mut matched = true;
            for (j, &tch) in tok_chars.iter().enumerate() {
                if chars[start + j] != tch {
                    matched = false;
                    break;
                }
            }
            if matched {
                let end = start + tok_chars.len() - 1;
                wrap_allowed_after[end] = true;
            }
        }
    }
    wrap_allowed_after
}
impl crate::engine::ecs::system::System for TextSystem {
    fn tick(
        &mut self,
        _world: &mut World,
        _visuals: &mut VisualWorld,
        _input: &crate::engine::user_input::InputState,
        _dt_sec: f32,
    ) {
        // Text expansion currently happens via registration.
    }
}
/// Whether a font (an atlas stem, or the built-in font for `None`) has a
/// signed distance field atlas beside it: `<stem>.sdf.dds` or `.png`. A
/// texture given as a whole file (with an extension) names one atlas, so no.
fn has_sdf_atlas(font_override: Option<&str>) -> bool {
    use crate::engine::runtime_assets;
    use std::path::Path;

    // The built-in font ships both atlases (packaged and Android builds too).
    let Some(stem) = font_override else {
        return true;
    };
    let path = stem.strip_prefix("file://").unwrap_or(stem);
    if Path::new(path).extension().is_some() || (path == stem && stem.contains(':')) {
        return false;
    }
    ["dds", "png"].iter().any(|ext| {
        let atlas = format!("{path}.sdf.{ext}");
        Path::new(&atlas).is_file() || runtime_assets::path(&atlas).is_file()
    })
}

fn font_texture_uri(font_override: Option<&str>, sdf: bool) -> String {
    use crate::engine::runtime_assets;
    use std::path::Path;

    let stem = font_override.unwrap_or("assets/textures/font_system");
    let path = stem.strip_prefix("file://").unwrap_or(stem);
    if Path::new(path).extension().is_some() || (path == stem && stem.contains(':')) {
        return stem.to_owned();
    }

    let variant = if sdf { ".sdf" } else { "" };
    let packaged = runtime_assets::configured();
    let candidate = |ext| format!("{stem}{variant}.{ext}");
    if font_override.is_none() && packaged {
        return runtime_assets::path(&candidate("png"))
            .to_string_lossy()
            .into_owned();
    }

    let (preferred, fallback) = if packaged {
        ("png", "dds")
    } else {
        ("dds", "png")
    };
    let preferred = candidate(preferred);
    let fallback = candidate(fallback);
    let exists = |uri: &str| {
        let path = uri.strip_prefix("file://").unwrap_or(uri);
        Path::new(path).is_file() || runtime_assets::path(path).is_file()
    };
    let uri = if !exists(&preferred) && exists(&fallback) {
        fallback
    } else {
        preferred
    };
    let path = uri.strip_prefix("file://").unwrap_or(&uri);
    if packaged && Path::new(path).is_relative() && runtime_assets::path(path).is_file() {
        return runtime_assets::path(path).to_string_lossy().into_owned();
    }
    uri
}

fn configure_sdf_material(world: &mut World, text_block: ComponentId, sdf: bool) {
    let existing = world
        .children_of(text_block)
        .iter()
        .copied()
        .find(|&child| world.component_label(child) == Some(SDF_MATERIAL_LABEL));
    match (sdf, existing) {
        (false, Some(source)) => {
            let _ = world.remove_component_subtree(source);
        }
        (true, None) => {
            let base = world.add_component(MaterialBaseComponent::default());
            let definition = world.add_component(MaterialDefinitionComponent {
                base,
                fragment_uri: crate::engine::runtime_assets::path("assets/shaders/font-sdf.frag")
                    .to_string_lossy()
                    .into_owned(),
                fields: vec!["threshold".into(), "smooth_edges".into()],
                opaque_bucket: None,
                builtin: None,
            });
            let source = world.add_component_boxed_named(
                SDF_MATERIAL_LABEL,
                Box::new(MaterialComponent {
                    definition,
                    environment: None,
                    values: [
                        ("threshold".into(), vec![0.5]),
                        (
                            "smooth_edges".into(),
                            vec![if cfg!(target_os = "android") {
                                0.0
                            } else {
                                1.0
                            }],
                        ),
                    ]
                    .into(),
                }),
            );
            let _ = world.add_child(definition, base);
            let _ = world.add_child(source, definition);
            let _ = world.add_child(text_block, source);
        }
        _ => {}
    }
}

fn uvs_for_glyph(ch: char, sdf: bool) -> Vec<[f32; 2]> {
    // Both atlases use ASCII order. The SDF atlas only stores the first eight
    // rows and has a four-texel border around each 24-texel glyph area.
    let code = if ch.is_ascii() { ch as u8 } else { b'?' };
    let row = f32::from(code / 16);
    let col = f32::from(code % 16);
    let (rows, inset) = if sdf { (8.0, 4.0 / 32.0) } else { (16.0, 0.0) };
    let u0 = (col + inset) / 16.0;
    let u1 = (col + 1.0 - inset) / 16.0;
    let v0 = (row + inset) / rows;
    let v1 = (row + 1.0 - inset) / rows;
    // Quad vertex order from MeshFactory::quad_2d():
    // 0 bottom-left, 1 bottom-right, 2 top-right, 3 top-left
    // Since row 0 is the *top* of the atlas, bottom vertices must use v1.
    vec![[u0, v1], [u1, v1], [u1, v0], [u0, v0]]
}
#[cfg(test)]
mod tests {
    use super::{OWNED_TEXT_BLOCK_LABEL, TextSystem};
    use crate::engine::ecs::World;
    use crate::engine::ecs::component::{
        SerializeComponent, TextComponent, TextInputGlyphHitComponent, TextureComponent,
        TransformComponent,
    };
    use crate::engine::graphics::VisualWorld;
    fn collect_descendants(
        world: &World,
        root: crate::engine::ecs::ComponentId,
    ) -> Vec<crate::engine::ecs::ComponentId> {
        let mut stack = vec![root];
        let mut out = Vec::new();
        while let Some(node) = stack.pop() {
            for child in world.children_of(node).iter().copied() {
                out.push(child);
                stack.push(child);
            }
        }
        out
    }

    #[test]
    fn sdf_glyphs_share_a_custom_material_and_use_the_sdf_atlas() {
        use super::super::material_system::MaterialSystem;
        use crate::engine::ecs::component::{TextureComponent, UVComponent};

        let mut world = World::default();
        let mut visuals = VisualWorld::new();
        let text = world.add_component(TextComponent::new("AB").with_sdf(true).with_separate_glyphs(true));
        let texture = world.add_component(TextureComponent::new("assets/textures/font_system"));
        world.add_child(text, texture).unwrap();

        let glyphs = TextSystem::default().register_text(&mut world, &mut visuals, text);
        assert_eq!(glyphs.len(), 2);
        let material = MaterialSystem::resolve_instance(&world, &mut visuals, glyphs[0].renderable)
            .expect("SDF material");
        for glyph in &glyphs {
            assert_eq!(
                MaterialSystem::resolve_instance(&world, &mut visuals, glyph.renderable),
                Some(material)
            );
            let atlas = world
                .get_component_by_id_as::<TextureComponent>(glyph.texture)
                .unwrap();
            assert_eq!(atlas.uri(), Some("assets/textures/font_system.sdf.dds"));
        }
        let uv = world
            .get_component_by_id_as::<UVComponent>(glyphs[0].uv)
            .unwrap();
        assert_eq!(uv.uvs[3], [36.0 / 512.0, 132.0 / 256.0]);

        let bitmap = world.add_component(TextComponent::new("A").with_sdf(false));
        let glyph = TextSystem::default().register_text(&mut world, &mut visuals, bitmap)[0];
        assert!(MaterialSystem::resolve_source(&world, glyph.renderable).is_none());
        let atlas = world
            .get_component_by_id_as::<TextureComponent>(glyph.texture)
            .unwrap();
        assert_eq!(atlas.uri(), Some("assets/textures/font_system.dds"));
    }

    #[test]
    fn text_defaults_to_sdf_only_for_fonts_with_an_sdf_atlas() {
        use super::super::material_system::MaterialSystem;

        let mut world = World::default();
        let mut visuals = VisualWorld::new();
        let built_in = world.add_component(TextComponent::new("A"));
        let glyph = TextSystem::default().register_text(&mut world, &mut visuals, built_in)[0];
        assert!(MaterialSystem::resolve_source(&world, glyph.renderable).is_some());

        // assets/textures/font has no font.sdf atlas beside it.
        let plain = world.add_component(TextComponent::new("A"));
        let texture = world.add_component(TextureComponent::new("assets/textures/font"));
        world.add_child(plain, texture).unwrap();
        let glyph = TextSystem::default().register_text(&mut world, &mut visuals, plain)[0];
        assert!(MaterialSystem::resolve_source(&world, glyph.renderable).is_none());
        let atlas = world
            .get_component_by_id_as::<TextureComponent>(glyph.texture)
            .unwrap();
        assert_eq!(atlas.uri(), Some("assets/textures/font.dds"));
    }

    #[test]
    fn register_text_owns_glyphs_under_one_private_stable_block() {
        let mut world = World::default();
        let mut visuals = VisualWorld::new();
        let text = world.add_component(TextComponent::new("cat").with_separate_glyphs(true));
        let mut text_system = TextSystem::default();

        let spawned = text_system.register_text(&mut world, &mut visuals, text);
        let block = TextSystem::owned_text_block(&world, text).expect("owned text block");

        assert_eq!(spawned.len(), 3);
        assert!(
            spawned
                .iter()
                .all(|glyph| world.parent_of(glyph.transform) == Some(block))
        );
        assert_eq!(
            world
                .children_of(text)
                .iter()
                .filter(|&&child| world.component_label(child) == Some(OWNED_TEXT_BLOCK_LABEL))
                .count(),
            1
        );
        assert!(world.children_of(block).iter().any(|&child| {
            world
                .get_component_by_id_as::<SerializeComponent>(child)
                .is_some_and(|serialize| !serialize.enabled)
        }));

        assert!(
            text_system
                .register_text(&mut world, &mut visuals, text)
                .is_empty()
        );
        assert_eq!(TextSystem::owned_text_block(&world, text), Some(block));
    }

    #[test]
    fn text_is_one_shared_run_mesh_by_default() {
        use crate::engine::ecs::component::MeshComponent;
        let mut world = World::default();
        let mut visuals = VisualWorld::new();
        let mut text_system = TextSystem::default();
        let mesh_key = |world: &World, glyph: &super::SpawnedGlyph| {
            world
                .get_component_by_id_as::<MeshComponent>(glyph.uv)
                .map(|mesh| mesh.key.clone())
                .expect("a run's mesh key")
        };
        let a = world.add_component(TextComponent::new("cat nap"));
        let spawned_a = text_system.register_text(&mut world, &mut visuals, a);
        assert_eq!(spawned_a.len(), 1, "one renderable for the whole text");
        let key = mesh_key(&world, &spawned_a[0]);
        assert!(key.starts_with("text_run:"));
        // The same text at another size shares the mesh (the run's transform scales it).
        let b = world.add_component(TextComponent::new("cat nap").with_font_size(2.0));
        let spawned_b = text_system.register_text(&mut world, &mut visuals, b);
        assert_eq!(mesh_key(&world, &spawned_b[0]), key);
        let c = world.add_component(TextComponent::new("cat map"));
        let spawned_c = text_system.register_text(&mut world, &mut visuals, c);
        assert_ne!(mesh_key(&world, &spawned_c[0]), key);
        // Nothing visible: no renderable.
        let blank = world.add_component(TextComponent::new("  "));
        assert!(text_system.register_text(&mut world, &mut visuals, blank).is_empty());
    }
    fn register_text_scales_spawned_glyphs_by_font_size() {
        let mut world = World::default();
        let mut visuals = VisualWorld::new();
        let text_id = world.add_component(TextComponent::new("A").with_font_size(0.25));
        let mut text_system = TextSystem::default();
        let spawned = text_system.register_text(&mut world, &mut visuals, text_id);
        assert_eq!(spawned.len(), 1);
        let glyph_t = world
            .get_component_by_id_as::<crate::engine::ecs::component::TransformComponent>(
                spawned[0].transform,
            )
            .expect("glyph transform");
        assert!((glyph_t.transform.scale[0] - 0.25).abs() < 1e-6);
        assert!((glyph_t.transform.scale[1] - 0.25).abs() < 1e-6);
    }
    fn register_text_marks_spawned_glyph_roots_serialize_off() {
        let mut world = World::default();
        let mut visuals = VisualWorld::new();
        let text_id = world.add_component(TextComponent::new("A"));
        let mut text_system = TextSystem::default();
        let spawned = text_system.register_text(&mut world, &mut visuals, text_id);
        assert_eq!(spawned.len(), 1);
        let serialize_marker = world
            .children_of(spawned[0].transform)
            .iter()
            .find(|&&child| {
                world
                    .get_component_by_id_as::<SerializeComponent>(child)
                    .is_some()
            })
            .copied()
            .expect("expected serialize marker on glyph root");
        assert!(
            world
                .get_component_by_id_as::<SerializeComponent>(serialize_marker)
                .is_some_and(|serialize| !serialize.enabled)
        );
    }
    fn measure_font_size_scales_text_advance_and_height() {
        let (w_small, h_small) = TextSystem::measure("AB", 0, true, &[], 0.5);
        let (w_large, h_large) = TextSystem::measure("AB", 0, true, &[], 2.0);
        assert!((w_small - 1.0).abs() < 1e-6);
        assert!((w_large - 4.0).abs() < 1e-6);
        assert!((h_small - 0.5).abs() < 1e-6);
        assert!((h_large - 2.0).abs() < 1e-6);
    }
    fn layout_position_for_index_matches_caret_local_position() {
        let text = "hello world";
        let pos = TextSystem::layout_position_for_index(text, 4, 6, true, &[], 1.0);
        let caret = TextSystem::caret_local_position(text, 4, 6, true, &[], 1.0);
        assert_eq!(pos, caret);
    }
    fn layout_position_for_index_wraps_to_second_line_after_wrapped_word() {
        let text = "hello world";
        let pos = TextSystem::layout_position_for_index(text, 7, 6, true, &[], 1.0);
        assert_eq!(pos, (1.5, -1.5));
    }
    fn layout_position_for_index_wraps_to_second_line_before_wrapped_word() {
        let text = "hello world";
        let pos = TextSystem::layout_position_for_index(text, 6, 6, true, &[], 1.0);
        assert_eq!(pos, (0.5, -1.5));
    }
    fn register_text_spawns_text_input_whitespace_helpers() {
        let mut world = World::default();
        let mut visuals = VisualWorld::new();
        let root = world.add_component(TransformComponent::new());
        let text_input = world.add_component(
            crate::engine::ecs::component::TextInputComponent::new("a b"),
        );
        let text = world.add_component(TextComponent::new("a b"));
        let _ = world.add_child(root, text_input);
        let _ = world.add_child(text_input, text);
        let rc =
            world.add_component(crate::engine::ecs::component::RaycastableComponent::enabled());
        let _ = world.add_child(text, rc);
        let mut text_system = TextSystem::default();
        let spawned = text_system.register_text(&mut world, &mut visuals, text);
        assert_eq!(spawned.len(), 2);
        let mut whitespace_hit_count = 0;
        for descendant in collect_descendants(&world, text) {
            if world
                .get_component_by_id_as::<TextInputGlyphHitComponent>(descendant)
                .is_some()
            {
                let has_texture = world.children_of(descendant).iter().copied().any(|grand| {
                    world
                        .get_component_by_id_as::<TextureComponent>(grand)
                        .is_some()
                });
                if !has_texture {
                    whitespace_hit_count += 1;
                }
            }
        }
        assert!(
            whitespace_hit_count >= 1,
            "expected at least one whitespace helper hit quad"
        );
    }
    fn register_text_does_not_spawn_whitespace_helpers_for_plain_text() {
        let mut world = World::default();
        let mut visuals = VisualWorld::new();
        let root = world.add_component(TransformComponent::new());
        let text = world.add_component(TextComponent::new("a b"));
        let _ = world.add_child(root, text);
        let rc =
            world.add_component(crate::engine::ecs::component::RaycastableComponent::enabled());
        let _ = world.add_child(text, rc);
        let mut text_system = TextSystem::default();
        let _ = text_system.register_text(&mut world, &mut visuals, text);
        let mut whitespace_hit_found = false;
        for descendant in collect_descendants(&world, text) {
            if world
                .get_component_by_id_as::<TextInputGlyphHitComponent>(descendant)
                .is_some()
            {
                let has_texture = world.children_of(descendant).iter().copied().any(|grand| {
                    world
                        .get_component_by_id_as::<TextureComponent>(grand)
                        .is_some()
                });
                if !has_texture {
                    whitespace_hit_found = true;
                }
            }
        }
        assert!(
            !whitespace_hit_found,
            "plain text should not spawn whitespace hit helpers"
        );
    }
}
