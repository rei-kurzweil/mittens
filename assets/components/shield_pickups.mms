import { shield_power_ups } from "./shield_power_ups.mms"

// Shield power-ups on short stands for practice scenes (practice_health).
// The player wears its built-in shield from the start (rooftop_player's
// player.shield); a click on a power-up refills it (blue) or adds red and
// yellow layers (yellow: the last of two or more), with feedback round the
// player (shield_recharge.mms). Give the player's health the shield with
// health.wear_shields(pickups.worn). Call put_back() when the wearer goes
// down: the shield starts its next life full and blue.
// player: a local rooftop player (its shield and shield_mount).
// pointers: kept for the callers' signature; power-ups take clicks.
// network (optional): { socket rank } to share with one peer: the peer sees
// power-ups used and their effect on your shield (copies on its side). Call
// connect(group, address, remote) with the peer's rooftop player (built
// with shield_mount = true) and disconnect() as the peer joins and leaves.
export fn shield_pickups(prefix, positions, player, pointers, network) {
    let socket = null
    if network { socket = network.socket }
    let power_ups = shield_power_ups({
        prefix = prefix positions = positions local = player socket = socket stands = true
    })
    fn connect(group, address, remote) {
        let mount = null
        if remote { mount = remote.shield_mount }
        power_ups.connect(group, address, mount)
    }
    return {
        root = power_ups.root put_back = power_ups.reset_local
        connect = connect disconnect = power_ups.disconnect
        worn = fn() { return player["shield"] }
    }
}
