// Editable groups: parts of a scene the editor selects and moves whole
// (docs/task/editor-scene-overrides-save.md). A group is a named transform
// with a Group {} child; a click on anything under it selects that
// transform. Merged meshes (plain CombineMesh) and roots marked
// Raycastable.disabled() can't be clicked, so while the editor is open each
// group gets an invisible, raycastable box, and nothing is added while it's
// closed.
//
// group: { root, edit_box ([centre, size] in the root's space), yaw?, pitch?
// (the box's turn: yaw about Y, then pitch about Z), marker? (true: add the
// Group {} marker while editing, for a root the scene doesn't mark itself) }.

type EditGroup = {
    root: any
    edit_box: any
    yaw?: f32      // default 0.0
    pitch?: f32    // default 0.0
    marker?: bool
    proxy?: any
    added_marker?: any
}

fn edit_proxy(group: EditGroup) -> any {
    let centre = group.edit_box[0]
    let size = group.edit_box[1]
    let yaw = 0.0
    let pitch = 0.0
    if group["yaw"] != null { yaw = group.yaw }
    if group["pitch"] != null { pitch = group.pitch }
    return T.position(centre[0], centre[1], centre[2]).rotation(0.0, yaw, 0.0) {
        name = "editor_group_proxy"
        T.rotation(0.0, 0.0, pitch).scale(size[0], size[1], size[2]) {
            // Opacity 0 with no custom material draws nothing.
            R.cube() { C.rgba(0.0, 0.0, 0.0, 1.0) Opacity.opacity(0.0) Raycastable.enabled() }
        }
    }
}

// on: add each group's proxy (and marker, if asked) once; off: remove them.
// The handles are kept on the group table. Groups whose root is gone (a
// respawned truck's old frame) are skipped.
export fn set_group_editing(groups: any, on: bool) {
    for group in groups {
        if !group.root || !group.root.is_alive() { continue }
        if on && group["proxy"] == null {
            let proxy = edit_proxy(group)
            group.root.attach(proxy)
            group.proxy = proxy
            if group["marker"] == true {
                let marker = Group { name = "editor_group_marker" }
                group.root.attach(marker)
                group.added_marker = marker
            }
        }
        if !on && group["proxy"] != null {
            if group.proxy.is_alive() { group.proxy.remove_subtree() }
            group.proxy = null
            if group["added_marker"] != null {
                if group.added_marker.is_alive() { group.added_marker.remove_subtree() }
                group.added_marker = null
            }
        }
    }
}
