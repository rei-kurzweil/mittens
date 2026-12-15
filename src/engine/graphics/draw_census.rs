//! A one-frame census of what the renderer draws, asked for from MMS
//! (`Performance.request_draw_census()`, the fps panel's "draws" button).
//! Nothing runs until it's asked for: the request is one flag, and the
//! census walks the draw streams once, at the end of that frame's render
//! preparation, then writes `benchmarks/draws-<unix time>.mms`.
//!
//! Every phase's draws are counted the way the renderer issues them: a
//! stream's `DrawBatch` op or a batch list's batch is one instanced draw call
//! (the sorted transparent list draws each of its instances on its own),
//! clip enter/exit ops one each. Counts are per view (the XR eyes each repeat
//! them). Each drawn instance is labelled by its shape (an authored built-in
//! such as `cube`, `gltf <file>` for imported geometry, `text`, or `combined`
//! for a CombineMesh batch), its material (a custom definition's fragment
//! file, else the built-in definition's name) and its owner (the nearest
//! named ancestor, past engine-made "__" nodes such as a Text's glyph block,
//! trailing numbers dropped so a row of copies groups).
use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::engine::ecs::component::renderable::AuthoredRenderableShape;
use crate::engine::ecs::component::{
    CombineMeshComponent, GLTFComponent, RenderableComponent, TextComponent,
};
use crate::engine::ecs::{ComponentId, World};
use crate::engine::graphics::visual_world::{DrawBatch, RenderOp, VisualWorld};

static REQUESTED: AtomicBool = AtomicBool::new(false);

/// Take a census at the end of the next frame's render preparation.
pub fn request() {
    REQUESTED.store(true, Ordering::Relaxed);
}

/// Whether a census was asked for (and clear the request).
pub(crate) fn take_request() -> bool {
    REQUESTED.swap(false, Ordering::Relaxed)
}

#[derive(Default)]
struct Tally {
    instances: usize,
    draws: usize,
}

#[derive(Default)]
struct Census {
    by_phase: HashMap<&'static str, Tally>,
    by_shape_material: HashMap<(String, String), Tally>,
    by_owner: HashMap<String, Tally>,
    instances: usize,
    draws: usize,
}

impl Census {
    /// One draw call of `instances` (indices into `VisualWorld::instances`).
    fn draw(&mut self, world: &World, visuals: &VisualWorld, phase: &'static str, instances: &[u32]) {
        self.draws += 1;
        self.instances += instances.len();
        let entry = self.by_phase.entry(phase).or_default();
        entry.draws += 1;
        entry.instances += instances.len();
        // A batch shares one mesh and material: label it by its first instance.
        let Some(&first) = instances.first() else { return };
        let Some(instance) = visuals.instances().get(first as usize) else { return };
        let shape = shape_label(world, instance.component);
        let material = material_label(visuals, instance.material_instance);
        let entry = self.by_shape_material.entry((shape, material)).or_default();
        entry.draws += 1;
        entry.instances += instances.len();
        // Owners can differ within a batch: count each instance's.
        let mut owners: HashMap<String, usize> = HashMap::new();
        for &index in instances {
            if let Some(instance) = visuals.instances().get(index as usize) {
                *owners.entry(owner_label(world, instance.component)).or_default() += 1;
            }
        }
        for (owner, count) in owners {
            let entry = self.by_owner.entry(owner).or_default();
            entry.draws += 1;
            entry.instances += count;
        }
    }

    fn stream(&mut self, world: &World, visuals: &VisualWorld, phase: &'static str, stream: (&[RenderOp], &[u32])) {
        let (ops, indices) = stream;
        for op in ops {
            match op {
                RenderOp::DrawBatch(batch) => {
                    let end = (batch.start + batch.count).min(indices.len());
                    self.draw(world, visuals, phase, &indices[batch.start.min(end)..end]);
                }
                RenderOp::EnterClip { instance_index, .. } | RenderOp::ExitClip { instance_index, .. } => {
                    self.draw(world, visuals, "stencil", &[*instance_index]);
                }
            }
        }
    }

    /// A batch list over its order array; `one_by_one`: each instance is
    /// its own draw (the sorted transparent list).
    fn batches(
        &mut self,
        world: &World,
        visuals: &VisualWorld,
        phase: &'static str,
        batches: &[DrawBatch],
        order: &[u32],
        one_by_one: bool,
    ) {
        for batch in batches {
            let end = (batch.start + batch.count).min(order.len());
            let indices = &order[batch.start.min(end)..end];
            if one_by_one {
                for index in indices {
                    self.draw(world, visuals, phase, std::slice::from_ref(index));
                }
            } else {
                self.draw(world, visuals, phase, indices);
            }
        }
    }
}

fn shape_label(world: &World, component: ComponentId) -> String {
    if let Some(shape) = world
        .get_component_by_id_as::<RenderableComponent>(component)
        .and_then(|renderable| renderable.authored_shape.as_ref())
    {
        if let AuthoredRenderableShape::Builtin(name) = shape {
            return (*name).to_string();
        }
        // The variant's name, e.g. "Cylinder { .. }" -> "cylinder".
        let debug = format!("{shape:?}");
        let name: String = debug.chars().take_while(|c| c.is_alphanumeric()).collect();
        return name.to_lowercase();
    }
    let mut node = Some(component);
    for _ in 0..16 {
        let Some(id) = node else { break };
        if world.get_component_by_id_as::<TextComponent>(id).is_some() {
            return "text".into();
        }
        if let Some(gltf) = world.get_component_by_id_as::<GLTFComponent>(id) {
            let file = gltf.uri.rsplit('/').next().unwrap_or(&gltf.uri);
            return format!("gltf {file}");
        }
        if world.get_component_by_id_as::<CombineMeshComponent>(id).is_some() {
            return "combined".into();
        }
        node = world.parent_of(id);
    }
    "mesh".into()
}

fn material_label(visuals: &VisualWorld, instance: Option<crate::engine::graphics::materials::MaterialInstanceId>) -> String {
    let Some(definition) = instance
        .and_then(|id| visuals.materials.instance(id))
        .and_then(|instance| visuals.materials.definition(instance.definition))
    else {
        return "default".into();
    };
    match &definition.custom {
        Some(custom) => custom
            .fragment_uri
            .rsplit('/')
            .next()
            .unwrap_or(&custom.fragment_uri)
            .to_string(),
        None => definition.name.to_string(),
    }
}

fn owner_label(world: &World, component: ComponentId) -> String {
    let mut node = Some(component);
    for _ in 0..12 {
        let Some(id) = node else { break };
        // Engine-made nodes ("__text_block", "__bg") name no owner: look past them.
        if let Some(label) = world
            .component_label(id)
            .filter(|label| !label.is_empty() && !label.starts_with("__"))
        {
            // "radio_left_pistol_0" and "_1" group as "radio_left_pistol".
            let trimmed = label.trim_end_matches(|c: char| c.is_ascii_digit() || c == '_');
            return if trimmed.is_empty() { label.to_string() } else { trimmed.to_string() };
        }
        node = world.parent_of(id);
    }
    "(unnamed)".into()
}

fn take(world: &World, visuals: &VisualWorld) -> Census {
    let mut census = Census::default();
    let streams: [(&'static str, (&[RenderOp], &[u32])); 7] = [
        ("opaque", visuals.opaque_stream()),
        ("cutout", visuals.cutout_stream()),
        ("outline", visuals.outline_stream()),
        ("refraction", visuals.refraction_stream()),
        ("rough_transmission", visuals.rough_transmission_stream()),
        ("transparent_single", visuals.transparent_single_stream()),
        ("overlay", visuals.overlay_stream()),
    ];
    for (phase, stream) in streams {
        census.stream(world, visuals, phase, stream);
    }
    census.batches(world, visuals, "background", visuals.background_batches(), visuals.background_order(), false);
    census.batches(
        world,
        visuals,
        "background_lit",
        visuals.background_occluded_lit_batches(),
        visuals.background_occluded_lit_order(),
        false,
    );
    census.batches(
        world,
        visuals,
        "background_lit_emissive",
        visuals.background_occluded_lit_emissive_batches(),
        visuals.background_occluded_lit_emissive_order(),
        false,
    );
    census.batches(world, visuals, "emissive", visuals.emissive_draw_batches(), visuals.emissive_draw_order(), false);
    census.batches(world, visuals, "emissive_cutout", visuals.emissive_cutout_batches(), visuals.emissive_cutout_order(), false);
    census.batches(
        world,
        visuals,
        "transparent_multi",
        visuals.transparent_multi_draw_batches(),
        visuals.transparent_multi_draw_order(),
        true,
    );
    census
}

fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

fn module(census: &Census, renderables: usize, unix: u64) -> String {
    fn sorted<K>(map: &HashMap<K, Tally>) -> Vec<(&K, &Tally)> {
        let mut rows: Vec<_> = map.iter().collect();
        rows.sort_by(|a, b| b.1.draws.cmp(&a.1.draws).then(b.1.instances.cmp(&a.1.instances)));
        rows
    }
    let mut out = String::new();
    let _ = writeln!(out, "// Draw census (src/engine/graphics/draw_census.rs), unix time {unix}.");
    let _ = writeln!(out, "// Per view; draws are instanced draw calls, instances what they draw.");
    let _ = writeln!(out, "export let renderables = {renderables}");
    let _ = writeln!(out, "export let draws = {}", census.draws);
    let _ = writeln!(out, "export let instances = {}", census.instances);
    let _ = writeln!(out, "export let by_phase = [");
    for (phase, tally) in sorted(&census.by_phase) {
        let _ = writeln!(out, "    {{ phase = {} draws = {} instances = {} }},", quoted(phase), tally.draws, tally.instances);
    }
    let _ = writeln!(out, "]");
    let _ = writeln!(out, "export let by_shape_material = [");
    for ((shape, material), tally) in sorted(&census.by_shape_material) {
        let _ = writeln!(
            out,
            "    {{ shape = {} material = {} draws = {} instances = {} }},",
            quoted(shape),
            quoted(material),
            tally.draws,
            tally.instances
        );
    }
    let _ = writeln!(out, "]");
    let _ = writeln!(out, "export let by_owner = [");
    for (owner, tally) in sorted(&census.by_owner) {
        let _ = writeln!(out, "    {{ owner = {} draws = {} instances = {} }},", quoted(owner), tally.draws, tally.instances);
    }
    let _ = writeln!(out, "]");
    out
}

/// Take the census and write it; the file's path.
pub(crate) fn write(world: &World, visuals: &VisualWorld) -> Result<String, String> {
    let census = take(world, visuals);
    let unix = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    std::fs::create_dir_all("benchmarks").map_err(|e| format!("cannot create benchmarks: {e}"))?;
    let path = format!("benchmarks/draws-{unix}.mms");
    std::fs::write(&path, module(&census, visuals.instance_count(), unix))
        .map_err(|e| format!("cannot write {path}: {e}"))?;
    Ok(path)
}
