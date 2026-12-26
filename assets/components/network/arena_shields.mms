import { shield_power_ups } from "../shield_power_ups.mms"

// Two-player arena shields: each player wears its built-in shield from the
// start (rooftop_player's local.shield), and the positions hold shield
// power-ups (shield_power_ups.mms: blue refills, the last of two or more is
// yellow and adds red and yellow layers). shared_player_health routes hits
// through local_equipped() and remote_equipped() (this machine's copy of the
// peer's shield, worn on remote.shield_mount while they're connected) and
// syncs shield damage by wear key; power-up uses and new lives travel as
// events, so both machines agree on each shield's layers.
// options (optional): kinds and hide_beyond, as shield_power_ups'.
// rank and mounts are kept for the callers' signature; shields no longer
// travel between players, so they aren't used.
export fn arena_shields(socket: any, rank: any, mounts: any, local: any, remote: any, positions: any, can_equip: any, options: any) -> any {
    let kinds = null
    let hide_beyond = null
    if options {
        kinds = options["kinds"]
        hide_beyond = options["hide_beyond"]
    }
    let power_ups = shield_power_ups({
        prefix = "arena" positions = positions local = local socket = socket can_use = can_equip
        kinds = kinds hide_beyond = hide_beyond
    })
    // One shield per player for the whole session: a constant wear key, so
    // cumulative shield damage keeps adding up across lives.
    let local_shield = local["shield"]
    if local_shield { local_shield.wear_key = fn() { return 1.0 } }
    let peer_shield = power_ups.remote_shield
    fn connect(group: any, address: str) {
        power_ups.connect(group, address, remote.shield_mount)
        let copy = peer_shield()
        if copy { copy.wear_key = fn() { return 1.0 } }
    }
    return {
        root = power_ups.root connect = connect disconnect = power_ups.disconnect
        // Power-ups are used with a click; nothing to bind per pointer.
        bind_pointer = fn(pointer) {}
        // A new life (or death): the built-in shield starts over, here and
        // on the peer's copy.
        drop_local = power_ups.reset_local
        local_equipped = fn() { return local_shield }
        remote_equipped = peer_shield
        local_mount = local.shield_mount remote_mount = remote.shield_mount
    }
}
