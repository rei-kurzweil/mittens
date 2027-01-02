import { pickup_power_panel } from "./pickup_power_panel.mms"
import { ship_vehicle_motion } from "./ship_vehicle_motion.mms"
import { pickup_driving } from "./pickup_driving.mms"
import { pickup_passenger_seat, pickup_bed_deck, pickup_bed_rails } from "./pickup_ride_seats.mms"
import { pickup_damage } from "./pickup_damage.mms"
import { truck_damage_readout } from "./truck_damage_readout.mms"
import { pickup_model_suspension_bindings, bind_pickup_model_suspension } from "./pickup_model_suspension.mms"
import { pickup_model_colliders } from "./pickup_model_colliders.mms"
import { pickup_anime_material } from "../materials/pickup_anime.mms"
import { pickup_speedometer } from "./pickup_speedometer.mms"
import { pickup_sliding_colliders } from "./pickup_sliding_colliders.mms"
import { pickup_springs } from "./pickup_springs.mms"
import { pickup_ride_height, pickup_ride_transition } from "./pickup_ride_height.mms"
import { pickup_hydraulics_panel } from "./pickup_hydraulics_panel.mms"
import { pickup_replication } from "../network/pickup_replication.mms"
import { attach_drops } from "../network/shared_mounts.mms"
import { steering_wheel } from "../steering_wheel.mms"
import { pickup_doors } from "./pickup_doors.mms"
import { light_headlights, pickup_headlight_glows } from "./pickup_headlights.mms"

// A player's truck gets to TOP_SPEED (m/s) in TOP_SPEED_SECONDS. Scripted
// drivers steer for SCRIPT_TOP_SPEED unless they pass their own speed_limit.
let TOP_SPEED=26.0
let TOP_SPEED_SECONDS=3.5
let SCRIPT_TOP_SPEED=6.5

// Original procedural geometry remains in pickup_truck_prototype.mms.
fn make_pickup(color, cargo, gravity_enabled, options) {
    let paint_color = color
    if paint_color == null { paint_color = [1.0, 0.86, 0.34] }
    let damage_threshold = 16.0
    if options && options["damage_threshold"] != null {
        damage_threshold = options.damage_threshold
    }
    let vehicle_id="pickup"
    if options && options["vehicle_id"] {vehicle_id=options.vehicle_id}
    let doors=pickup_doors(vehicle_id)
    let network={link=null group=null address=null}
    let bindings=pickup_model_suspension_bindings()
    let drive=Acceleration.drive().max_speed(TOP_SPEED).reach_in(TOP_SPEED_SECONDS) {name="pickup_drive_acceleration"}
    let springs=pickup_springs()
    let damage=pickup_damage({})
    let batch=CombineMesh.keep_transforms() {
        name="pickup_painted_body"
        // Kept in the vertices, so uv0 stays free for a texture. Paint colour is
        // an instance multiplier, so every truck shares one bake.
        AmbientOcclusion.vertices().proximity_radius(1.20).cavity_radius(0.56).strength(0.34)
    }
    let model=GLTF("assets/models/mitten_pickup.glb") {
        name="pickup_model"
        pickup_anime_material()
        Selectable.off()
    }
    on(model,"GLTFInitialized",fn(event) {
        for binding in bindings {
            // Each wheel exports rubber first and the metal rim second.
            let tire=event.gltf.query("[name='"+binding.wheel+"'] > renderable")
            if tire {
                let tread=Texture.from_png("assets/textures/vehicles/tire-tread.png") {}
                tire.attach(tread)
            }
        }
        bind_pickup_model_suspension(event.gltf,bindings,drive,springs)
        let chassis=event.gltf.query("#truck")
        if chassis {
            let cabin=event.gltf.query("#truck > renderable")
            // Combine only stationary geometry. CombineMesh adds no transform,
            // so reparenting these parts retains their authored local poses.
            chassis.attach(batch)
            // The first source supplies the combined mesh's shared paint colour.
            if cabin && paint_color!=null {
                cabin.set_color([paint_color[0],paint_color[1],paint_color[2],1.0])
            }
            for renderable in event.gltf.query_all("#truck > renderable") { batch.attach(renderable) }
            // The doors hang on hinges outside the static batch.
            doors.install(event.gltf,chassis,paint_color)
            if network.group {doors.connect(options.socket,network.group,network.address)}
            // The headlights stay out: the batch's one paint colour would tint them.
            light_headlights(event.gltf)
            for name in ["car_seat","car_seat.passenger_seat","hood","roof","wheel_wells","truck_bed"] {
                let part=event.gltf.query("[name='"+name+"']")
                if part { batch.attach(part) }
            }
            // Each closed imported primitive owns its damage state. Keep the
            // open lower cabin intact; wheels and springs remain independent.
            for part_mesh in event.gltf.query_all("renderable") {
                if part_mesh!=cabin {
                    let part_damage=Destroyable.threshold(damage_threshold).remove_below(0.67) {name="pickup_imported_part_damage"}
                    part_mesh.attach(part_damage)
                }
            }
            // Physical panel collision is explicit. Decorative coils and tires
            // stay ray-queryable/destroyable without costly moving contact BVHs.
            for panel_name in ["door_left","door_right","roof","truck_bed","wheel_wells"] {
                for panel_mesh in event.gltf.query_all("[name='"+panel_name+"'] > renderable") {
                    let contact=Collidable.static().friction(0.85) {}
                    panel_mesh.attach(contact)
                }
            }
            // The one that turns is steering_wheel.mms; older exports of the
            // model still have their own. Last, as the loops above see it.
            let modelled_wheel=event.gltf.query("[name='steering_wheel']")
            if modelled_wheel {modelled_wheel.remove_subtree()}
        }
    })
    // Items released over the bed attach to it and ride the truck. Interior
    // of the authored bed in chassis space: floor ~0.6, walls to ~1.36.
    let bed_zone=Zone.cube([0.78,0.45,0.92]).receive_drops(0) {name="pickup_bed_cargo_zone"}
    let bed_cargo=T.position(0,1.05,1.68) {name="pickup_bed_cargo_frame" bed_zone}
    let mounts=null
    let bed_mount=null
    if options && options["mounts"] {mounts=options.mounts}
    if options && options["bed_mount"]!=null {bed_mount=options.bed_mount}
    attach_drops(bed_zone,mounts,bed_mount)
    // The same for the whole cab, floor to roof: seats, dash and floor. One box,
    // looked at only when something is let go, however many things are in it.
    let cab_zone=Zone.cube([0.82,0.72,0.60]).receive_drops(0) {name="pickup_cab_cargo_zone"}
    let cab_cargo=T.position(0,1.24,-0.15) {name="pickup_cab_cargo_frame" cab_zone}
    attach_drops(cab_zone,null,null)
    let body=T.position(0.047,0,-0.568) {
        name="pickup_chassis_frame"
        T.position(0,0.180146,0).rotation(0,Math.pi,0) {
            name="pickup_model_frame"
            model
        }
        // Sources sit just ahead of the authored headlight faces, pointing -Z.
        for side in [-1,1] {
            T.position(side*0.49,1.09,-1.57).rotation(0,Math.pi,0) {
                name="pickup_headlight_"+side
                SL.color(1.0,0.93,0.82).intensity(12.0).distance(25.0).angle(0.50).penumbra(0.40)
            }
        }
        pickup_headlight_glows()
        pickup_bed_rails()
        T.position(0,0.64,1.50) {
            name="pickup_bed_cargo_mount"
            if cargo!=null { cargo }
        }
        bed_cargo
        cab_cargo
    }
    let pose=T.position(-0.047,0,0.568) {name="pickup_chassis_pose" pickup_ride_transition() body}
    let truck=T {
        name="pickup_truck"
        // Owns the static batches and the separate dashboard pieces.
        // No cut material: a holed part keeps the truck's own paint.
        Destroyable.threshold(damage_threshold).remove_below(0.67) {}
        pose
        // Rounded movement zones and static proxies remain an upright collision
        // approximation while the visible chassis is raised or tilted.
        pickup_model_colliders()
    }
    fn apply_compression(corner,ratio,raw) {
        for binding in bindings {
            if corner==null || corner==binding.corner {
                binding.ratio=Math.clamp(ratio,0.35,1.35)
                binding.raw=raw
                if binding.actuator {
                    if raw {binding.actuator.set_compression(binding.ratio)}
                    else {binding.actuator.set_ride_compression(binding.ratio)}
                }
            }
        }
    }
    let ride=pickup_ride_height(bindings,pose,fn(corner,ratio) {apply_compression(corner,ratio,false)})
    fn can_control() {
        if !network.link {return true}
        return network.link.claim()
    }
    fn controls_changed() {if network.link {network.link.changed()}}
    fn adjust(corner,ratio) {if can_control() {ride.adjust(corner,ratio) controls_changed()}}
    fn reset() {if can_control() {ride.reset() controls_changed()}}
    truck.set_suspension_compression=fn(corner,ratio) {ride.clear_pose() apply_compression(corner,ratio,true)}
    truck.adjust_ride_height=adjust
    truck.reset_ride_height=reset
    truck.ride_height_status=ride.status
    let hydraulics=pickup_hydraulics_panel({adjust=adjust reset=reset status=ride.status})
    body.attach(hydraulics)
    let motion=ship_vehicle_motion(truck,"pickup_velocity")
    // A direct child is an existing body-local Velocity gravity override.
    let gravity=Gravity.enabled(gravity_enabled!=false) {name="pickup_gravity"}
    motion.attach(gravity)
    motion.attach(drive)
    // The common vehicle input: { throttle steering brake } from any source,
    // a mounted player's stick, a control script or events. Throttle and
    // steering are -1 to 1, and hold until the next call. speed_limit (m/s)
    // defaults to SCRIPT_TOP_SPEED; full_speed=true (the driver's seat) uses
    // the truck's whole range.
    fn set_control_input(input: any) {
        let throttle=0.0 let steering=0.0 let brake=false
        if input["throttle"]!=null {throttle=input.throttle}
        if input["steering"]!=null {steering=input.steering}
        if input["brake"]!=null {brake=input.brake==true}
        // The truck's damage owns operability: dead wheels cost traction (and
        // drag, set as they die); without both front wheels it can't drive or
        // steer itself, but it isn't held: blasts and other trucks still push
        // it. Only a wrecked engine holds the brake on.
        throttle=throttle*damage.traction()
        if !damage.drivable() {throttle=0.0 steering=0.0}
        if damage.wrecked() {brake=true}
        if input["full_speed"]==true {
            drive.set_drive(throttle,steering,brake)
            return
        }
        let limit=SCRIPT_TOP_SPEED
        if input["speed_limit"]!=null {limit=input.speed_limit}
        drive.set_drive(throttle,steering,brake,limit)
    }
    truck.set_control_input=set_control_input
    motion.set_control_input=set_control_input
    truck.attach(pickup_sliding_colliders(truck))
    // Hold the truck up off its wheels while it has gravity.
    truck.attach(springs.root)
    let power=pickup_power_panel(fn() {if can_control() {truck.set_powered(!truck.powered())}})
    // The HUD: speedometer, damage readout and hydraulics buttons. It draws,
    // runs and takes clicks only while the truck is on and someone is in the
    // cab (you, a peer or a script at the wheel, or you beside them). The
    // power button is always there.
    let scripted_driver = { active = false }
    let cab={passenger=false remote=false hud=false}
    fn following() {
        if !network.link {return false}
        return !network.link.owns_motion()
    }
    let speedometer=pickup_speedometer({
        velocity=fn() {return motion.linear()} following=following
        position=fn() {return truck.world_trs().translation}
    })
    // Seen through the top of the steering wheel, tilted up to the driver's
    // eyes, its top level with the dash's (whose face is at z -0.53).
    let speedometer_spot=T.position(-0.38,1.48,-0.497).rotation(-0.33,0,0) {name="pickup_speedometer_spot" speedometer.root}
    body.attach(speedometer_spot)
    // Beside it, tilted the same way.
    let damage_readout=truck_damage_readout(damage,{height=0.14})
    let readout_spot=T.position(-0.18,1.48,-0.497).rotation(-0.33,0,0) {name="pickup_damage_readout_spot" damage_readout.root}
    body.attach(readout_spot)
    fn refresh_hud() {
        let status=truck.drive_status()
        let occupied=status.mounted || scripted_driver.active || cab.remote || cab.passenger
        let shown=status.powered && occupied
        if shown==cab.hud {return}
        cab.hud=shown
        speedometer.set_active(shown)
        damage_readout.set_active(shown)
        hydraulics.set_active(shown)
    }
    fn mount_changed(occupied) {
        if network.link {network.link.mount_changed(occupied)}
        refresh_hud()
    }
    // Tilted back, so that its shaft goes into the dash below the speedometer.
    let wheel=steering_wheel({name="pickup_steering_wheel" turned=fn(steering) {truck.wheel_turned()}})
    let wheel_spot=T.position(-0.352,1.465,-0.271).rotation(-0.45,0,0) {name="pickup_steering_wheel_spot" wheel.root}
    body.attach(wheel_spot)
    body.attach(pickup_driving(truck,motion,[-0.33,1.78,0.30],fn(value) {power.show_power(value) controls_changed() refresh_hud()},mount_changed,drive,[-0.325,1.11,0.21],wheel))
    truck.claim_script_driver = fn() {
        if scripted_driver.active || truck.drive_status().mounted || !can_control() { return false }
        scripted_driver.active = true
        truck.set_remote_occupied(true)
        mount_changed(true)
        return true
    }
    truck.release_script_driver = fn() {
        if !scripted_driver.active { return }
        scripted_driver.active = false
        truck.set_remote_occupied(false)
        mount_changed(false)
    }
    truck.script_driver_active = fn() { return scripted_driver.active }
    body.attach(power)
    // The passenger seat and the bed deck sit beside the driver's seat on the
    // truck root; see pickup_ride_seats. The bed's collision context rides the
    // chassis (so it tilts with the hydraulics) and excludes the whole truck.
    // Engine and wheel integrity (see pickup_damage) ride the chassis.
    body.attach(damage.parts)
    truck.damage=damage
    // A destroyed wheel comes off (its tire and rim), its corner drops onto
    // the ground and drags; all back on repair.
    damage.set_on_wheel(fn(index,dead) {
        let node=bindings[index]["wheel_node"]
        if node {node.set_rendered(!dead)}
        ride.set_dropped(["fl","fr","rl","rr"][index],dead)
        drive.set_drag(damage.drag())
    })
    truck.repair_damage=damage.repair
    truck.set_on_wrecked=damage.set_on_wrecked
    let passenger=pickup_passenger_seat()
    body.attach(passenger.frames)
    truck.attach(passenger.mountable)
    let shared_id=""
    if options && options["socket"] {shared_id=vehicle_id}
    let bed=pickup_bed_deck(body, truck, shared_id)
    body.attach(bed.frames)
    truck.attach(bed.mountable)
    // Whether this machine's player rides it anywhere: the driver's seat
    // (drive_status), the passenger seat or the bed. A seated or carried
    // rider isn't put under the truck, so a query for them finds nothing.
    let aboard={bed=false}
    on(passenger.mountable,"MountStarted",fn(event) {cab.passenger=true refresh_hud()})
    on(passenger.mountable,"MountEnded",fn(event) {cab.passenger=false refresh_hud()})
    on(bed.mountable,"MountStarted",fn(event) {aboard.bed=true})
    on(bed.mountable,"MountEnded",fn(event) {aboard.bed=false})
    truck.riders_aboard=fn() {return cab.passenger || aboard.bed || truck.in_drivers_seat()}
    body.attach(bed.context)
    // Solid parts of the cargo (a turret's disc), in the cargo mount's frame,
    // so bed riders can stand on them.
    if options && options["bed_footing"] {
        let footing=options.bed_footing
        // Bind with let: a component written inline as an argument stays unbuilt.
        let cargo_footing=T.position(0,0.64,1.50) {name="pickup_bed_cargo_footing" footing}
        bed.context.attach(cargo_footing)
    }
    if options && options["socket"] {
        // Whoever last drove it sends its motion, while it moves; the other
        // one's copy is moved by the blend alone, its Velocity off. Needs a
        // ReplicationScope above the truck.
        let shared=Replicated.id(vehicle_id) {name="pickup_shared"}
        let probe=MotionProbe.space("world") {name="pickup_motion_probe"}
        let blend=MotionBlend.over(0.075).snap(4.0).settle(0.15).enabled(false) {name="pickup_motion_blend"}
        truck.attach(probe)
        truck.attach(blend)
        truck.attach(shared)
        // scripted: an NPC of theirs is at the wheel, not them.
        fn follow_peer(following,occupied,scripted) {
            if following { scripted_driver.active = false }
            truck.set_remote_occupied(occupied && scripted)
            cab.remote=following && occupied
            refresh_hud()
            motion.reset()
            if following {drive.set_drive(0,0,false)}
            gravity.set_enabled(!following && gravity_enabled!=false)
            // Last: with them gone, whoever was in their lap takes the truck over,
            // which comes back here.
            truck.set_peer_driving(following && occupied && !scripted)
        }
        fn apply_controls(powered,ratios) {
            truck.set_powered(powered)
            if ride.apply_ratios(ratios) {hydraulics.refresh()}
        }
        let link=pickup_replication({
            socket=options.socket name=vehicle_id rank=options.rank shared=shared
            powered=truck.powered mounted=fn() {return scripted_driver.active || truck.drive_status().mounted}
            scripted=truck.script_driver_active
            hydraulics=ride.ratios apply_controls=apply_controls follow_peer=follow_peer
        })
        network.link=link
        motion.connect=fn(group,address) {
            network.group=group
            network.address=address
            link.connect(group,address)
            doors.connect(options.socket,group,address)
        }
        motion.disconnect=fn() {
            network.group=null
            network.address=null
            link.disconnect()
            doors.disconnect()
        }
        motion.dispose_replication=fn() {
            network.group=null
            network.address=null
            link.dispose()
            doors.disconnect()
        }
        motion.owns_motion=link.owns_motion
    }
    return motion
}

// For a shared pickup pass { socket, vehicle_id, rank }, then call
// connect(group, address) and disconnect() with the scene's peer lifecycle, and
// put it under a ReplicationScope, in a scene with a MultiplayerSession.
// Pass { mounts, bed_mount } (shared_mounts() and a numeric id unique in the
// scene) to sync items dropped in the bed; without them the bed is local.
// options.damage_threshold overrides the default damage per cell before a cut.
// cargo rides the bed (its frame: chassis (0, 0.64, 1.50), the floor 0.04
// below); options.bed_footing, in that frame, joins the bed's collisions.
export fn pickup_truck(color, cargo, gravity_enabled, options) {
    return make_pickup(color,cargo,gravity_enabled,options)
}
