// Attach to the tracked head. Rocket sweeps need a box collision zone; the
// same zone is the pistol ray target. The avatar meshes share its hit tag.
// hit_only: a passenger's sits inside the truck's own collision spheres, and
// as an obstacle it shoved the truck they rode every step.
export fn player_hitbox(name) {
    let zone = Zone.cube([0.24, 0.50, 0.22]) {
        name = name
        Collidable.slide().response("read_only").hit_only() {}
        Raycastable.enabled()
    }
    zone.player_hit_zone = zone
    // Keeps the rig's scale, so a tiny player's hitbox shrinks with them.
    let root = TOP.fork_trs().extract_yaw() {
        T.position(0.0, -0.38, 0.0) {
            Selectable.off()
            zone
        }
    }
    fn tag_model(model) {
        for part in model.query_all("renderable") { part.player_hit_zone = zone }
    }
    return { root = root zone = zone tag_model = tag_model }
}
