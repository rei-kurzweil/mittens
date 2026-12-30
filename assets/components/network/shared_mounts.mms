// Shared attachment frames addressed by authored numeric ids. Each peer
// registers its own copy of a frame (a truck bed, an avatar's equipment
// slot) under the same id, so a shared item is mounted with one event and
// then rides that frame locally. A frame may register late (an avatar's
// slots appear once its model loads, and again after a swap): wait(id, fn)
// calls fn once it is (at once if it already is).
export fn shared_mounts() -> any {
    let frames = {}
    let waiting = {}
    fn register(id: f32, frame: any) {
        let key = "" + id
        frames[key] = frame
        let pending = waiting[key]
        if pending {
            waiting[key] = null
            for callback in pending { callback() }
        }
    }
    fn frame(id: f32) -> any { return frames["" + id] }
    fn wait(id: f32, callback: any) -> any {
        let key = "" + id
        if frames[key] { return callback() }
        if !waiting[key] { waiting[key] = [] }
        waiting[key].push(callback)
    }
    // The local player's hands (rooftop_player's share_equipment): find(pointer)
    // is the id of the hand frame that pointer holds things in, or null.
    let hands = { find = null }
    fn set_hands(find: any) { hands.find = find }
    fn hand(pointer: any) -> any {
        if !hands.find { return null }
        return hands.find(pointer)
    }
    return { register = register frame = frame wait = wait set_hands = set_hands hand = hand }
}

// Releases into `zone` attach the item there at its release pose, with no
// limit on how many items it holds. When `mounts` and `id` are given, the
// zone is also a shared mount: a shared item announces the new mount to its
// peer through `shared_mount_changed`. Unshared items attach locally only.
export fn attach_drops(zone: any, mounts: any, id: any) {
    if mounts && id != null { mounts.register(id, zone) }
    on(zone, "ZoneDropped", fn(drop) {
        let pose = drop.target.world_trs()
        zone.attach(drop.target)
        drop.target.world_trs(pose)
        if id != null && drop.target.shared_mount_changed {
            drop.target.shared_mount_changed(id)
        }
    })
}
