import { str } from "types"

// Guns players took off downed NPCs. A taken gun still hangs from the NPC's
// wrist, so let go of it would follow that NPC about once it got up again;
// keep(weapon) (npc_mitten's on_weapon_taken) parks it under `root` where it
// is instead, and it outlives the NPC. Past MAX_LOOSE_WEAPONS the oldest one
// nobody holds is removed. forward_input(kind, event) passes players'
// triggers on to them (ship_input_controller's extra tools).
let MAX_LOOSE_WEAPONS = 6

export fn taken_weapons(root: any) -> any {
    let state = { loose = [] }
    fn keep(weapon: any) {
        let pose = weapon.world_trs()
        root.attach(weapon)
        weapon.world_trs(pose)
        state.loose.push(weapon)
        if len(state.loose) <= MAX_LOOSE_WEAPONS { return }
        let kept = []
        let dropped = false
        for loose in state.loose {
            if !dropped && !loose.player_holds() {
                loose.remove_subtree()
                dropped = true
            } else {
                kept.push(loose)
            }
        }
        state.loose = kept
    }
    fn forward_input(kind: str, event: any) {
        for loose in state.loose { loose.grip.ship_input(kind, event) }
    }
    return { keep = keep forward_input = forward_input }
}
