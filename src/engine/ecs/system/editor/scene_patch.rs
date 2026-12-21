//! Editor scene patches (docs/task/editor-scene-overrides-save.md, Part B).
//!
//! The editor records which nodes a gizmo moved (or the editor removed)
//! since it opened. Saving rewrites a marked region at the end of the scene
//! file itself (added the first time): plain MMS that, on the scene's first
//! frame, finds each node by selector and match index and calls its methods
//! (`update_transform`, `remove_subtree`), then drops its frame handler. The
//! scene is otherwise untouched, and nothing changes in how it loads.
//!
//! A node's path is anchored at its nearest ancestor (or itself) with a name
//! no other component has, then descends by child steps (`Type#name`, or
//! `Type` for an unnamed node). Type-only chains from the world root would
//! also match runtime-spawned nodes (NPCs, shots), whose order shifts between
//! runs; a unique anchor keeps the match index stable.

use std::sync::Mutex;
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

static EDITS: Mutex<SceneEdits> = Mutex::new(SceneEdits {
    entries: Vec::new(),
});

/// Runs `f` on the recorded edits (one set for the process: one world, one
/// editor).
pub fn with_scene_edits<R>(f: impl FnOnce(&mut SceneEdits) -> R) -> R {
    f(&mut EDITS.lock().unwrap_or_else(|poisoned| poisoned.into_inner()))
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

static SCENE_PATH: Mutex<Option<PathBuf>> = Mutex::new(None);

/// The scene file loaded from the command line (`load <file>`), which Save
/// patch rewrites.
pub fn set_scene_path(path: impl Into<PathBuf>) {
    *SCENE_PATH.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(path.into());
}

pub fn scene_path() -> Option<PathBuf> {
    SCENE_PATH
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone()
}

/// The region's first and last lines; everything between them (and them) is
/// replaced on each save.
pub const PATCH_BEGIN: &str = "// ---- editor patch: written by the editor's Save patch; this region is replaced on each save ----";
pub const PATCH_END: &str = "// ---- end editor patch ----";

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

/// One node's change in a patch region: how to find it and the method call
/// made on it (`update_transform([..], [..], [..])`, `remove_subtree()`).
#[derive(Debug, Clone, PartialEq)]
pub struct RegionEntry {
    pub selector: String,
    pub index: usize,
    pub count: usize,
    pub action: String,
}

impl RegionEntry {
    fn from_edit(edit: &SceneEdit) -> Self {
        let action = match &edit.kind {
            SceneEditKind::Transform(trs) => format!(
                "update_transform({}, {}, {})",
                vec3(trs.translation),
                vec3(quat_to_euler_xyz(trs.rotation_quat_xyzw)),
                vec3(trs.scale)
            ),
            SceneEditKind::Removed => "remove_subtree()".to_owned(),
        };
        Self {
            selector: edit.path.selector.clone(),
            index: edit.path.index,
            count: edit.path.count,
            action,
        }
    }
}

/// Reads a string literal as `string_literal` writes it; returns it and the
/// rest of the text after its closing quote.
fn read_string_literal(text: &str) -> Option<(String, &str)> {
    let mut chars = text.strip_prefix('"')?.char_indices();
    let mut out = String::new();
    while let Some((at, c)) = chars.next() {
        match c {
            '\\' => out.push(chars.next()?.1),
            '"' => return Some((out, &text[at + 2..])),
            other => out.push(other),
        }
    }
    None
}

/// The entries in a patch region (as `patch_region` writes them); lines it
/// doesn't recognise are skipped.
pub fn parse_region_entries(region: &str) -> Vec<RegionEntry> {
    let mut entries = Vec::new();
    let mut lines = region.lines().map(str::trim);
    while let Some(line) = lines.next() {
        let Some(rest) = line.strip_prefix("let n") else {
            continue;
        };
        let Some((variable, rest)) = rest.split_once(" = editor_patch_node(") else {
            continue;
        };
        let Some((selector, rest)) = read_string_literal(rest) else {
            continue;
        };
        let mut numbers = rest
            .trim_start_matches(',')
            .trim_end_matches(')')
            .split(',')
            .map(|n| n.trim().parse::<usize>());
        let (Some(Ok(index)), Some(Ok(count))) = (numbers.next(), numbers.next()) else {
            continue;
        };
        let Some(call) = lines.next() else { break };
        let prefix = format!("if n{variable} {{ n{variable}.");
        let Some(action) = call
            .strip_prefix(prefix.as_str())
            .and_then(|a| a.strip_suffix(" }"))
        else {
            continue;
        };
        entries.push(RegionEntry {
            selector,
            index,
            count,
            action: action.to_owned(),
        });
    }
    entries
}

/// The entries to save: those in the file's current region for nodes not
/// changed this session (moves saved in an earlier run), then this session's
/// edits, which replace any for the same node.
pub fn merged_entries(existing: &[RegionEntry], edits: &SceneEdits) -> Vec<RegionEntry> {
    let fresh: Vec<RegionEntry> = edits.entries.iter().map(RegionEntry::from_edit).collect();
    let mut out: Vec<RegionEntry> = existing
        .iter()
        .filter(|old| {
            !fresh
                .iter()
                .any(|new| new.selector == old.selector && new.index == old.index)
        })
        .cloned()
        .collect();
    out.extend(fresh);
    out
}

/// The patch region's MMS source for `entries`, from PATCH_BEGIN to
/// PATCH_END. Hand edits inside an older region are kept only as far as
/// `parse_region_entries` reads them.
pub fn patch_region(entries: &[RegionEntry]) -> String {
    let mut out = String::new();
    out.push_str(PATCH_BEGIN);
    out.push_str(
        "\n// Moves made in the editor, applied on the first frame. Delete the region to drop them.\n\
         // editor_patch_node(selector, index, count): the index-th of query_all(selector), which had\n\
         // count matches when saved. A different count means the scene changed shape.\n\
         fn editor_patch_node(selector: str, index: f32, count: f32) -> any {\n\
         \x20   let found = query_all(selector)\n\
         \x20   if len(found) != count { print(\"[editor patch] \" + selector + \": \" + len(found) + \" matches, saved with \" + count) }\n\
         \x20   if index >= len(found) {\n\
         \x20       print(\"[editor patch] \" + selector + \": no match \" + index + \", skipped\")\n\
         \x20       return null\n\
         \x20   }\n\
         \x20   return found[index]\n\
         }\n\
         fn editor_apply_patch() {\n",
    );
    for (i, entry) in entries.iter().enumerate() {
        out.push_str(&format!(
            "    let n{i} = editor_patch_node({}, {}, {})\n",
            string_literal(&entry.selector),
            entry.index,
            entry.count
        ));
        out.push_str(&format!("    if n{i} {{ n{i}.{} }}\n", entry.action));
    }
    out.push_str(
        "}\n\
         let editor_patch = { handle = null }\n\
         editor_patch.handle = on_global(\"FrameTick\", fn(event) {\n\
         \x20   editor_patch.handle.remove()\n\
         \x20   editor_apply_patch()\n\
         })\n",
    );
    out.push_str(PATCH_END);
    out.push('\n');
    out
}

/// The scene's current patch region, if it has one.
pub fn existing_region(scene: &str) -> Option<&str> {
    let begin = scene.find(PATCH_BEGIN)?;
    let end = scene.find(PATCH_END)?;
    (end > begin).then(|| &scene[begin..end + PATCH_END.len()])
}

/// `scene` with its patch region replaced by `region` (or `region` appended
/// after a blank line when it has none). An empty edit set removes the
/// region.
pub fn with_patch_region(scene: &str, region: Option<&str>) -> String {
    let (before, after) = match (scene.find(PATCH_BEGIN), scene.find(PATCH_END)) {
        (Some(begin), Some(end)) if end > begin => {
            let mut after = &scene[end + PATCH_END.len()..];
            after = after.strip_prefix('\n').unwrap_or(after);
            (&scene[..begin], after)
        }
        _ => (scene, ""),
    };
    let mut out = before.trim_end_matches('\n').to_owned();
    out.push('\n');
    if let Some(region) = region {
        out.push('\n');
        out.push_str(region);
    }
    out.push_str(after);
    out
}

/// Rewrites the scene file's patch region: its entries for nodes not
/// changed this session, then the recorded edits (refreshed from the world
/// first). Saving again without changes writes the same file. Returns how
/// many entries it wrote.
pub fn save_scene_patch(world: &World, scene: &Path) -> std::io::Result<usize> {
    let source = std::fs::read_to_string(scene)?;
    let existing = existing_region(&source)
        .map(parse_region_entries)
        .unwrap_or_default();
    let entries = with_scene_edits(|edits| {
        edits.refresh(world);
        merged_entries(&existing, edits)
    });
    let count = entries.len();
    let region = (!entries.is_empty()).then(|| patch_region(&entries));
    std::fs::write(scene, with_patch_region(&source, region.as_deref()))?;
    Ok(count)
}

/// Save patch, from the editor settings panel: the loaded scene's file.
pub fn save_loaded_scene_patch(world: &World) {
    let Some(scene) = scene_path() else {
        eprintln!("[editor patch] no scene file was loaded (`load <file>`): nothing to save to");
        return;
    };
    match save_scene_patch(world, &scene) {
        Ok(count) => println!("[editor patch] saved {count} change(s) to {}", scene.display()),
        Err(error) => eprintln!("[editor patch] can't save to {}: {error}", scene.display()),
    }
}

/// Clear changes, from the editor settings panel: forgets this session's
/// moves. Moves already saved stay in the file (delete its region to drop
/// them).
pub fn clear_scene_edits() {
    let count = with_scene_edits(|edits| {
        let count = edits.entries.len();
        edits.clear();
        count
    });
    println!("[editor patch] cleared {count} recorded change(s)");
}

#[cfg(test)]
#[path = "scene_patch_tests.rs"]
mod tests;
