// Radio Tower in the morning. XR by default; set MITTENS_VIEW=desktop for a preview.
// MITTENS_MULTIPLAYER_ROLE=host|client and MITTENS_MULTIPLAYER_ADDR on the client.
// Gameplay uses UDP 7041 (host) and 7042 (client).
import { radio_tower_scene } from "../assets/components/radio_tower_scene.mms"

radio_tower_scene({ morning = true })

// ---- editor patch: written by the editor's Save patch; this region is replaced on each save ----
// Moves made in the editor, applied on the first frame. Delete the region to drop them.
// editor_patch_node(selector, index, count): the index-th of query_all(selector), which had
// count matches when saved. A different count means the scene changed shape.
fn editor_patch_node(selector: str, index: f32, count: f32) -> any {
    let found = query_all(selector)
    if len(found) != count { print("[editor patch] " + selector + ": " + len(found) + " matches, saved with " + count) }
    if index >= len(found) {
        print("[editor patch] " + selector + ": no match " + index + ", skipped")
        return null
    }
    return found[index]
}
fn editor_apply_patch() {
    let n0 = editor_patch_node("transform#fountain_tower_0", 0, 1)
    if n0 { n0.update_transform([-14.0, 16.968, -7.0], [0.0, 0.0, 0.0], [1.0, 1.0, 1.0]) }
    let n1 = editor_patch_node("transform#fountain_tower_2", 0, 1)
    if n1 { n1.update_transform([-12.5, 15.31023, 0.0], [0.0, 0.00717, 0.0], [1.0, 1.0, 1.0]) }
    let n2 = editor_patch_node("transform#fountain_truss_8", 0, 1)
    if n2 { n2.update_transform([-13.02331, 19.61287, -3.6469], [0.11635, 1.53089, 1.43565], [1.0, 1.0, 1.0]) }
    let n3 = editor_patch_node("transform#fountain_truss_7", 0, 1)
    if n3 { n3.update_transform([-22.37892, 2.23331, 7.90199], [0.0, 0.00109, 0.0], [1.0, 1.0, 1.0]) }
    let n4 = editor_patch_node("transform#fountain_truss_9", 0, 1)
    if n4 { n4.update_transform([-13.16964, 1.2475, -6.8664], [0.0, 0.0, 0.0], [1.0, 1.0, 1.0]) }
}
let editor_patch = { handle = null }
editor_patch.handle = on_global("FrameTick", fn(event) {
    editor_patch.handle.remove()
    editor_apply_patch()
})
// ---- end editor patch ----
