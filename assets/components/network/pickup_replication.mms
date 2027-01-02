import { f32, str } from "types"
import { shared_events } from "./shared_events.mms"

// What a shared truck has besides its motion. Where it is and who owns it is
// its Replicated's job, which sends nothing while it stands still. Here:
// engine and hydraulics, sent when they change, and who is at the wheel, when
// that changes; all of it once more to a peer who joins.
//
// Getting in or using the controls takes the truck over. Occupied, it can't be
// taken, and whoever else gets in the driver's seat rides along until it's
// free. Of two who get in at once, the one the host heard first has it.
//
// options:
//   socket, rank (1 host, 2 client), name (the vehicle's id)
//   shared         the truck's Replicated
//   powered(), hydraulics(), mounted(), scripted()
//                  the engine, four ratios, whether anyone here is at the
//                  wheel, and whether that's a script
//   apply_controls(powered, ratios)
//   follow_peer(following, occupied, scripted)
//                  hears of every change: following is that they move it,
//                  occupied that they're at the wheel
type PickupReplicationOptions = {
    socket: any
    rank: f32
    name: str
    shared: any
    powered: any
    hydraulics: any
    mounted: any
    scripted: any
    apply_controls: any
    follow_peer: any
}

// Who is at the wheel, as sent.
let NOBODY = 0
let PLAYER = 1
let SCRIPT = 2

export fn pickup_replication(options: PickupReplicationOptions) -> any {
    // wanted: taken over here, but not yet in the eyes of its Replicated.
    let here = { occupied = NOBODY wanted = false }
    let there = { occupied = NOBODY }
    // number counts changes, and the newest stands.
    let controls = { number = 0 applying = false }
    let told = { following = false occupied = false scripted = false }
    let parts = { events = null pump = null }

    fn announce() {
        parts.events.send(JSON.stringify({
            number = controls.number powered = options.powered() hydraulics = options.hydraulics() occupied = here.occupied
        }))
    }
    fn owns() -> any { return here.wanted || options.shared.is_mine() }
    fn refresh() {
        let following = !owns()
        let occupied = following && there.occupied != NOBODY
        let scripted = following && there.occupied == SCRIPT
        if following == told.following && occupied == told.occupied && scripted == told.scripted { return }
        told.following = following
        told.occupied = occupied
        told.scripted = scripted
        options.follow_peer(following, occupied, scripted)
    }
    // Whether the truck may be used here; takes it over if need be.
    fn claim() -> any {
        if owns() { return true }
        if there.occupied != NOBODY { return false }
        here.wanted = true
        options.shared.claim()
        parts.pump.bypass(false)
        refresh()
        return true
    }
    // They have it: whoever is at the wheel here isn't driving.
    fn give_up() {
        here.wanted = false
        if here.occupied == NOBODY { return }
        here.occupied = NOBODY
        options.shared.set_claimable(true)
        announce()
    }
    // The engine or the hydraulics were used here.
    fn changed() {
        if controls.applying || !owns() { return }
        controls.number = controls.number + 1
        announce()
    }
    fn mount_changed(occupied: any) {
        if occupied && !claim() { return }
        if !owns() { return }
        let now = NOBODY
        if occupied {
            now = PLAYER
            if options.scripted() { now = SCRIPT }
        }
        if now == here.occupied { return }
        here.occupied = now
        options.shared.set_claimable(now == NOBODY)
        announce()
    }
    fn receive(text: str) {
        let got = JSON.try_parse_object(text)
        if got == null { return }
        there.occupied = got.occupied
        if there.occupied != NOBODY && !options.shared.is_mine() { give_up() }
        // Both changed it at once: the host's stands.
        if got.number > controls.number || (got.number == controls.number && options.rank == 2) {
            controls.number = got.number
            controls.applying = true
            options.apply_controls(got.powered, got.hydraulics)
            controls.applying = false
        }
        refresh()
    }

    parts.events = shared_events({ socket = options.socket name = options.name + ".controls" apply = receive })
    // Ask again while its last driver's leaving is still on its way.
    parts.pump = on(world, "FrameTick", fn(event) {
        if here.wanted && !options.shared.is_mine() {
            options.shared.claim()
            return
        }
        here.wanted = false
        parts.pump.bypass(true)
    })
    parts.pump.bypass(true)
    on(options.shared, "ReplicatedOwnerChanged", fn(event) {
        here.wanted = false
        if !event.is_mine {
            // Somebody is at the wheel here, and as far as is known not there.
            if there.occupied == NOBODY && options.mounted() {
                claim()
                return
            }
            give_up()
        }
        refresh()
    })

    fn connect(group: any, address: str) {
        parts.events.connect(group, address)
        // A joiner takes the host's controls, whatever it did alone.
        if options.rank == 2 { controls.number = 0 }
        announce()
    }
    fn disconnect() {
        parts.events.disconnect()
        there.occupied = NOBODY
        refresh()
    }
    // The truck is being replaced: nothing it does from here on is sent.
    fn dispose() {
        parts.events.dispose()
        parts.pump.remove()
        options.shared.set_enabled(false)
    }
    return { claim = claim changed = changed mount_changed = mount_changed
        connect = connect disconnect = disconnect owns_motion = owns dispose = dispose }
}
