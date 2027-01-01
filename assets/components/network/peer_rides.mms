import { f32, str } from "types"
import { shared_events } from "./shared_events.mms"

// Metres a lift or a forward changes before they are announced again.
let LIFT_STEP = 0.01

// What each player rides, as a number small enough for every pose. Boarding a
// vehicle or changing seats starts a new ride, announced once over the
// reliable events ({ ride, vehicle, seat, lift, forward }) and again to a peer who joins;
// each pose then carries only the number, 0 on foot.
//
// vehicle is a Mountable.shared id, seat the name of the Mountable.seat
// transform sat on ("" standing in a truck bed or a train), lift the metres
// above it, on something that was on the seat, and forward the metres ahead of
// it, in someone's lap. A new lift or forward alone is announced again under the
// same number.
//
// options: socket, remote() (the peer's player or null).
type PeerRidesOptions = {
    socket: any
    remote: any
}
export fn peer_rides(options: PeerRidesOptions) -> any {
    let mine = { number = 0 last = 0 vehicle = "" seat = "" lift = 0.0 forward = 0.0 }
    let theirs = { number = 0 vehicle = "" seat = "" lift = 0.0 forward = 0.0 seated = false }

    let events = shared_events({ socket = options.socket name = "rides" apply = fn(text: str) {
        let ride = JSON.try_parse_object(text)
        if ride == null { return }
        theirs.number = ride.ride
        theirs.vehicle = ride.vehicle
        theirs.seat = ride.seat
        theirs.lift = ride.lift
        theirs.forward = ride.forward
    } })
    fn announce() {
        if mine.number == 0 { return }
        events.send(JSON.stringify({ ride = mine.number vehicle = mine.vehicle seat = mine.seat lift = mine.lift forward = mine.forward }))
    }
    // The local player's ride number, announced if it's new.
    fn current(vehicle: str, seat: str, lift: f32, forward: f32) -> f32 {
        if vehicle != mine.vehicle || seat != mine.seat {
            mine.vehicle = vehicle
            mine.seat = seat
            mine.lift = lift
            mine.forward = forward
            mine.number = 0
            if vehicle != "" {
                mine.last = mine.last + 1
                mine.number = mine.last
                announce()
            }
        } else if Math.abs(lift - mine.lift) > LIFT_STEP || Math.abs(forward - mine.forward) > LIFT_STEP {
            mine.lift = lift
            mine.forward = forward
            announce()
        }
        return mine.number
    }
    // The vehicle a received pose is relative to: "" for the world, null
    // while its ride hasn't been announced here.
    fn vehicle(number: f32) -> any {
        if number == 0 {
            theirs.number = 0
            theirs.vehicle = ""
            theirs.seat = ""
            return ""
        }
        if number != theirs.number { return null }
        return theirs.vehicle
    }
    // Put the peer's avatar in its ride's seat, or up again. Called with each
    // pose: their avatar may have been swapped, or the vehicle spawned late.
    fn sit() {
        let player = options.remote()
        if !player || (theirs.seat == "" && !theirs.seated) { return }
        theirs.seated = theirs.seat != ""
        player.avatar().sit_on(theirs.vehicle, theirs.seat, theirs.lift, theirs.forward)
    }
    fn disconnect() {
        events.disconnect()
        theirs.number = 0
        theirs.vehicle = ""
        theirs.seat = ""
        theirs.seated = false
    }
    fn connect(group: any, address: str) {
        events.connect(group, address)
        announce()
    }
    return { connect = connect disconnect = disconnect current = current vehicle = vehicle sit = sit }
}
