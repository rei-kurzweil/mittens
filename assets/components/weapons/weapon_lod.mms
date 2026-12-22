// A weapon's visuals hidden beyond `distance` from the viewer, by an LOD
// inside the grip, so it goes wherever the weapon goes (on a shelf, carried,
// dropped). `parts` is a T holding the visuals only: grab zones, wells and
// projectiles stay outside it. With no distance, `parts` as it is (an NPC's
// gun, drawn as long as its holder is).
export fn weapon_lod(distance: f32, parts: any) -> any {
    if distance == null { return parts }
    return LOD.hysteresis(1.0) {
        parts
        LOD.level(distance) {}
    }
}
