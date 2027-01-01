import { f32, str, vec3 } from "types"
import { hold_rider_walking } from "./seat_rider_walking.mms"

// Ride-only places: the passenger seat in the cab, and the bed as a deck you
// stand and walk on. Neither ever takes the driving controls.
// Chassis space, like pickup_driving. A peer's rider sits in the seat on this
// machine too (peer_players), but nothing stops both players taking it.
//
// Each Mountable goes on the truck root beside the driver's. A grip anywhere
// on the truck mounts the free seat whose entry zone holds the rider's head,
// so the zones must not overlap: the driver's covers the left door (x < -0.35,
// z < 0.75), the passenger's the right door, and the bed's the whole bed plus
// a margin outside its walls and tailgate (z > 0.8).

// The box over a cab seat's cushion (top at y 1.02) where a sitter goes, in
// chassis space: whatever loose is in it lifts them, 0.30 at most, which puts
// their eyes just under the roof. x: the middle of their hips.
export fn pickup_seat_cushion(name: str, x: f32) -> any {
    return T.position(x, 1.17, 0.13) {
        name = name + "_frame"
        Zone.cube([0.18, 0.15, 0.19]) { name = name }
    }
}

// Builders run only in the constructor chain, not on a live component, so
// each variant is its own chain; returning it from a function builds it.
fn ride_mountable(prefix: str, entry: any, seat: any, dismount: any, auto_zone: any, hips: any, cushion: any) -> any {
    if auto_zone {
        return Mountable.entry_zone(entry).mount_anchor(seat).dismount_anchor(dismount).seat(hips).cushion(cushion).auto_mount_zone(auto_zone).on_grip() {
            name=prefix+"_mountable"
        }
    }
    return Mountable.entry_zone(entry).mount_anchor(seat).dismount_anchor(dismount).seat(hips).cushion(cushion).on_grip() {
        name=prefix+"_mountable"
    }
}

// hips: where the rider's hip joints rest on the seat (they face the
// truck's way); the peer finds it by its name, prefix + "_hips".
fn ride_seat(prefix: str, entry_center: vec3, entry_half_extents: vec3, eye: vec3, exit: vec3, auto_zone: any, hip_joints: vec3) -> any {
    let entry_frame=T.position(entry_center[0],entry_center[1],entry_center[2]) { name=prefix+"_entry_frame" }
    let entry=Zone.cube(entry_half_extents).at(entry_frame).role("vehicle_entry") { name=prefix+"_entry_zone" }
    let seat=T.position(eye[0],eye[1],eye[2]) { name=prefix+"_rider_eye_anchor" }
    let dismount=T.position(exit[0],exit[1],exit[2]) { name=prefix+"_dismount_anchor" }
    let hips=T.position(hip_joints[0],hip_joints[1],hip_joints[2]) { name=prefix+"_hips" }
    let cushion_frame=pickup_seat_cushion(prefix+"_cushion", hip_joints[0])
    let cushion=cushion_frame.query("#"+prefix+"_cushion")
    let mountable=ride_mountable(prefix, entry, seat, dismount, auto_zone, hips, cushion)
    hold_rider_walking(mountable)
    // Bind with let so the frames are built and callers can attach to them;
    // a component written inline in a table stays an unbuilt expression.
    let frames=T { name=prefix+"_seat" entry_frame entry seat dismount hips cushion_frame }
    return { frames=frames mountable=mountable }
}

// Mirrors the driver's entry, eye and exit across the cab.
// Its cushion's top is at y 1.03 and its backrest's face at z 0.34.
export fn pickup_passenger_seat() -> any {
    return ride_seat("pickup_passenger", [1.2,1.05,-0.25], [0.85,1.05,1.0], [0.33,1.78,0.30], [1.95,1.65,-0.25], null, [0.41,1.11,0.21])
}

// A solid box in the bed's collision context, in chassis space.
fn deck_box(position, size) {
    return T.position(position[0], position[1], position[2]).scale(size[0], size[1], size[2]) {
        Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
    }
}

// The bed is a carry deck, not a seat: feet entering it (x +-0.74, z ~0.8 to
// 2.56, from the floor at ~0.6 up to 2.2, so jumping in over the walls
// counts) put the rider on the truck's movement basis, and they keep walking,
// crouching and jumping there until they leave the bed's entry zone (the bed
// plus about 0.4 m past its walls and tailgate). While aboard they collide
// with this context's floor, walls and tailgate, plus the world
// outside the truck, but not the truck's own hull.
// The deck frame and the context follow the chassis, so a rider tilts and
// lifts with the hydraulics as well as with the truck on a ramp; passthrough
// still skips the whole truck.
// Returns { frames, mountable, context }: attach frames and context to the
// chassis, and the mountable to the truck root. shared_id ("" for none) names
// the truck to the other player's machine, for whoever rides anywhere on it.
export fn pickup_bed_deck(chassis, truck, shared_id) {
    let board_frame=T.position(0,1.4,1.68) { name="pickup_bed_board_frame" }
    let board=Zone.cube([0.74,0.8,0.88]).at(board_frame) { name="pickup_bed_board_zone" }
    let entry_frame=T.position(0,1.4,1.9) { name="pickup_bed_entry_frame" }
    let entry=Zone.cube([1.2,1.3,1.1]).at(entry_frame).role("vehicle_entry") { name="pickup_bed_entry_zone" }
    let context=CollisionContext.passthrough(true).exclude(truck) {
        name="pickup_bed_context"
        deck_box([0,0.55,1.68],[1.60,0.10,1.84])
        for side in [-1,1] { deck_box([side*0.84,0.98,1.68],[0.12,0.76,1.84]) }
        // The cab's back wall stands taller, so the bed never leads into the cab.
        deck_box([0,1.30,0.70],[1.80,1.40,0.12])
        deck_box([0,0.98,2.66],[1.80,0.76,0.12])
    }
    let mountable=Mountable.carry().entry_zone(entry).auto_mount_zone(board).context(context).mount_anchor(chassis).shared(shared_id) {
        name="pickup_bed_mountable"
    }
    let frames=T { name="pickup_bed_seat" board_frame board entry_frame entry }
    return { frames=frames mountable=mountable context=context }
}

// Grab rails along the tops of the bed's side walls and tailgate (chassis
// space, beside the deck boxes above). Climbable: grip one in XR and pull
// down to climb over the wall; once the feet are in the bed the deck carries
// the rider. The bed's own panels are merged into the truck's static batch,
// so the rails are separate renderables the grip ray can hit.
fn bed_rail(position, size) {
    return T.position(position[0], position[1], position[2]).scale(size[0], size[1], size[2]) {
        R.cube() { C.rgba(0.16, 0.16, 0.18, 1.0) Raycastable.enabled() }
    }
}
export fn pickup_bed_rails() {
    return T {
        name="pickup_bed_rails"
        Climbable {}
        for side in [-1,1] { bed_rail([side*0.84,1.385,1.68],[0.08,0.05,1.80]) }
        bed_rail([0,1.385,2.66],[1.70,0.05,0.08])
    }
}
