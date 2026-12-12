//! Editor scene patches (docs/task/editor-scene-overrides-save.md, Part B).
//!
//! The editor records which nodes a gizmo moved (or the editor removed)
//! since it opened. Saving writes `<scene>.patch.mms` beside the scene: plain
//! MMS that finds each node by selector and match index and calls its
//! methods (`update_transform`, `remove_subtree`). Loading the scene runs the
//! patch after the script has built it.
//!
//! A node's path is anchored at its nearest ancestor (or itself) with a name
//! no other component has, then descends by child steps (`Type#name`, or
//! `Type` for an unnamed node). Type-only chains from the world root would
//! also match runtime-spawned nodes (NPCs, shots), whose order shifts between
//! runs; a unique anchor keeps the match index stable.

use std::cell::RefCell;
use std::path::{Path, PathBuf};

use crate::engine::ecs::component::TransformComponent;
use crate::engine::ecs::{ComponentId, World};
use crate::engine::transform::TransformTrs;

/// Where a node is: an MMQ selector, the node's index among
/// `query_all(selector)` matches, and how many matches there were.
#[derive(Debug, Clone, PartialEq)]
pub struct NodePath {
    pub selector: String,
    pub index: usize,
    pub count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SceneEditKind {
    /// Its local TRS is written at save (the last one seen if it's gone).
    Transform(TransformTrs),
    Removed,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SceneEdit {
    pub component: ComponentId,
    pub path: NodePath,
    pub kind: SceneEditKind,
}

/// The edits recorded since the editor opened (or was last cleared), one
/// per node, in the order first recorded.
#[derive(Debug, Default, Clone)]
pub struct SceneEdits {
    pub entries: Vec<SceneEdit>,
}

thread_local! {
    static EDITS: RefCell<SceneEdits> = RefCell::new(SceneEdits::default());
}

/// Runs `f` on this thread's recorded edits (the world lives on the main
/// thread; tests get one set per test thread).
pub fn with_scene_edits<R>(f: impl FnOnce(&mut SceneEdits) -> R) -> R {
    EDITS.with(|edits| f(&mut edits.borrow_mut()))
}

impl SceneEdits {
    /// A gizmo finished moving `component`: keep its current local TRS. Its
    /// path is taken the first time, before later edits can change siblings.
    pub fn record_transform(&mut self, world: &World, component: ComponentId) -> bool {
        let Some(transform) = world.get_component_by_id_as::<TransformComponent>(component) else {
            return false;
        };
        let trs = transform.trs();
        if let Some(entry) = self.entries.iter_mut().find(|e| e.component == component) {
            if !matches!(entry.kind, SceneEditKind::Removed) {
                entry.kind = SceneEditKind::Transform(trs);
            }
            return true;
        }
        let Some(path) = node_path(world, component) else {
            return false;
        };
        self.entries.push(SceneEdit {
            component,
            path,
            kind: SceneEditKind::Transform(trs),
        });
        true
    }

    /// The editor is about to remove `component`: record it while its path
    /// still resolves.
    pub fn record_removed(&mut self, world: &World, component: ComponentId) -> bool {
        if let Some(entry) = self.entries.iter_mut().find(|e| e.component == component) {
            entry.kind = SceneEditKind::Removed;
            return true;
        }
        let Some(path) = node_path(world, component) else {
            return false;
        };
        self.entries.push(SceneEdit {
            component,
            path,
            kind: SceneEditKind::Removed,
        });
        true
    }

    /// Refreshes each moved node's TRS from the world (it may have been
    /// moved since it was recorded, by another drag or by the inspector).
    pub fn refresh(&mut self, world: &World) {
        for entry in &mut self.entries {
            if let SceneEditKind::Transform(trs) = &mut entry.kind
                && let Some(transform) =
                    world.get_component_by_id_as::<TransformComponent>(entry.component)
            {
                *trs = transform.trs();
            }
        }
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// `examples/radio-morning.mms` -> `examples/radio-morning.patch.mms`.
pub fn patch_path_for_scene(scene: &Path) -> PathBuf {
    let stem = scene
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    scene.with_file_name(format!("{stem}.patch.mms"))
}

fn ident_safe(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_' || c == '-')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// One step of a path: `Type#name`, `Type[name='...']` for a name MMQ can't
/// write after `#`, or `Type` alone for an unnamed node (or a name holding a
/// quote).
fn segment(world: &World, id: ComponentId) -> Option<String> {
    let ty = world.component_name(id)?;
    let name = world.component_label(id).unwrap_or("");
    Some(if name.is_empty() {
        ty.to_owned()
    } else if ident_safe(name) {
        format!("{ty}#{name}")
    } else if !name.contains('\'') {
        format!("{ty}[name='{name}']")
    } else {
        ty.to_owned()
    })
}

fn name_is_unique(world: &World, name: &str) -> bool {
    !name.is_empty()
        && world
            .all_components()
            .filter(|&id| world.component_label(id) == Some(name))
            .take(2)
            .count()
            == 1
}

/// All matches in the order MMS `query_all(selector)` returns them (world
/// roots in turn, each subtree in DFS pre-order).
pub fn query_all_matches(world: &World, selector: &str) -> Vec<ComponentId> {
    let mut matches = Vec::new();
    for root in world.world_roots() {
        matches.extend(world.find_all_components(root, selector));
    }
    matches
}

/// The selector, match index and match count that find `id` again after the
/// scene script rebuilds the same tree.
pub fn node_path(world: &World, id: ComponentId) -> Option<NodePath> {
    world.get_component_record(id)?;
    // Up from the node to its anchor: the first with a unique name, else the
    // world root.
    let mut chain = vec![id];
    let mut current = id;
    loop {
        let name = world.component_label(current).unwrap_or("");
        if ident_safe(name) && name_is_unique(world, name) {
            break;
        }
        match world.parent_of(current) {
            Some(parent) => {
                chain.push(parent);
                current = parent;
            }
            None => break,
        }
    }
    let segments = chain
        .iter()
        .rev()
        .map(|&node| segment(world, node))
        .collect::<Option<Vec<_>>>()?;
    let selector = segments.join(" > ");
    let matches = query_all_matches(world, &selector);
    let index = matches.iter().position(|&m| m == id)?;
    Some(NodePath {
        selector,
        index,
        count: matches.len(),
    })
}

/// Euler angles (pitch about X, yaw about Y, roll about Z, radians) in the
/// order `update_transform` and `T.rotation` take them: q = qx * qy * qz.
pub fn quat_to_euler_xyz(q: [f32; 4]) -> [f32; 3] {
    let [x, y, z, w] = q;
    let m02 = 2.0 * (x * z + y * w);
    let pitch_yaw_roll = if m02.abs() < 0.999_999 {
        let m12 = 2.0 * (y * z - x * w);
        let m22 = 1.0 - 2.0 * (x * x + y * y);
        let m01 = 2.0 * (x * y - z * w);
        let m00 = 1.0 - 2.0 * (y * y + z * z);
        [(-m12).atan2(m22), m02.asin(), (-m01).atan2(m00)]
    } else {
        // Yaw at +-90 degrees: pitch and roll share an axis; put it all in pitch.
        let m21 = 2.0 * (y * z + x * w);
        let m11 = 1.0 - 2.0 * (x * x + z * z);
        [m21.atan2(m11), m02.clamp(-1.0, 1.0).asin(), 0.0]
    };
    pitch_yaw_roll.map(|v| if v == 0.0 { 0.0 } else { v })
}

/// A number as MMS source: up to 5 decimals, trailing zeros trimmed, and
/// always with a decimal point (`2.0`, `-0.35`).
fn number(value: f32) -> String {
    let value = if value.abs() < 0.000_005 { 0.0 } else { value };
    let mut text = format!("{value:.5}");
    while text.ends_with('0') && !text.ends_with(".0") {
        text.pop();
    }
    text
}

fn vec3(v: [f32; 3]) -> String {
    format!("[{}, {}, {}]", number(v[0]), number(v[1]), number(v[2]))
}

fn string_literal(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

/// The patch file's MMS source for `edits` against `scene_name` (for its
/// header comment). Hand edits to an older file are not kept: saving
/// rewrites it from the recorded set.
pub fn patch_source(scene_name: &str, edits: &SceneEdits) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "// Editor changes to {scene_name}, applied after it loads (docs/task/editor-scene-overrides-save.md).\n\
         // Written by the editor's Save patch; delete this file to drop them.\n\
         // patch_node(selector, index, count): the index-th of query_all(selector), which had\n\
         // count matches when saved. A different count means the scene changed shape.\n\
         fn patch_node(selector, index, count) {{\n\
         \x20   let found = query_all(selector)\n\
         \x20   if len(found) != count {{ print(\"[patch] \" + selector + \": \" + len(found) + \" matches, saved with \" + count) }}\n\
         \x20   if index >= len(found) {{\n\
         \x20       print(\"[patch] \" + selector + \": no match \" + index + \", skipped\")\n\
         \x20       return null\n\
         \x20   }}\n\
         \x20   return found[index]\n\
         }}\n\n\
         export fn apply_patch() {{\n"
    ));
    for (i, edit) in edits.entries.iter().enumerate() {
        let path = &edit.path;
        out.push_str(&format!(
            "    let n{i} = patch_node({}, {}, {})\n",
            string_literal(&path.selector),
            path.index,
            path.count
        ));
        match &edit.kind {
            SceneEditKind::Transform(trs) => out.push_str(&format!(
                "    if n{i} {{ n{i}.update_transform({}, {}, {}) }}\n",
                vec3(trs.translation),
                vec3(quat_to_euler_xyz(trs.rotation_quat_xyzw)),
                vec3(trs.scale)
            )),
            SceneEditKind::Removed => {
                out.push_str(&format!("    if n{i} {{ n{i}.remove_subtree() }}\n"))
            }
        }
    }
    out.push_str("}\n");
    out
}

/// Writes `<scene>.patch.mms` from the recorded edits (refreshed from the
/// world first). Returns the path written.
pub fn save_scene_patch(world: &World, scene: &Path) -> std::io::Result<PathBuf> {
    let path = patch_path_for_scene(scene);
    let scene_name = scene
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let source = with_scene_edits(|edits| {
        edits.refresh(world);
        patch_source(&scene_name, edits)
    });
    std::fs::write(&path, source)?;
    Ok(path)
}

#[cfg(test)]
#[path = "scene_patch_tests.rs"]
mod tests;
