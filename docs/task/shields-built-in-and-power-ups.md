# Shields: every player wears one; power-ups refill or layer it

Date: 2026-12-06

Status: landed in MMS, unbuilt and untested.

Related: [pickup script power](pickup-script-power-and-continuous-physics.md)
(unrelated vehicle "pickup"), [glow splat material](glow-splat-material-base.md),
[equipment slot strip](equipment-slot-hover-inventory-strip.md) (why a grabbed
power-up looked like it went into the inventory).

## Asked (2026-12-06)

- Every player starts with a shield that recharges, in every example.
- The shield power-up only recharges the player's shield. A yellow power-up
  (its own look) extends it: yellow, then red, then the blue default, three
  bars in those colours.
- Clear feedback when a power-up is used (gripping one looked like putting
  it in the inventory): `shield_recharge.mms`, a 2 s animation of gaussian
  splats round the player, annular-segment glows orbiting at different
  heights and speeds and one larger glow that swells and fades; blue for
  the blue power-up, yellow and light red for the yellow one.

## Design

- **Built-in shield.** `rooftop_player` makes a shield mount on every player
  unless `shield_mount = false` (peers' copies still pass it explicitly), and
  the local player wears `energy_shield(..., { worn = true })` there from
  the start, returned as `player.shield`, with the HUD meter as its
  listener. NPCs and peers' bodies don't get one: NPCs bring their own
  (target_practice, npc_replication), and a peer's is this machine's copy
  (below).
- **Layers** (`energy_sheild.mms`): blue (the old integrity, 100), red and
  yellow (0 until a yellow power-up, then 100 each). Damage drains yellow,
  then red, then blue. `integrity()` is the total, so every existing
  "charged?" check (`integrity() > 0`) and NPC sync still holds. Recovery
  (4 s after the last hit, +20/s) refills **blue only**; red and yellow come
  only from a yellow power-up. New: `layers()`, `recharge_full()` (blue
  power-up), `add_layers()` (yellow: blue full plus red and yellow),
  `reset()` (new life: blue full, no layers). The hit shell is tinted by the
  outermost layer left. The listener is `listener(total, show)`.
- **HUD** (`shield_hud.mms`): `set_layers({ blue red yellow }, show)`. With
  blue only, one full-height blue bar as before; layered, three bands in
  the same frame (yellow on top, red, blue), so the health bar's stacking is
  unchanged. `set_integrity` stays as the blue-only form.
- **Power-ups** (`shield_power_ups.mms`, new): the pulsing device
  (`energy_sheild.mms`'s `shield_device`, now shared) in blue or yellow,
  used with a **click** (trigger / left mouse button), never grabbed, so it
  can't end up in a hand or an equipment slot. Using one applies it, plays
  `shield_recharge` on the player's shield mount, shows the meter, and
  removes the device for 30 s (`RESPAWN_SECONDS`). By default the last of
  two or more positions is yellow, the rest blue (`kinds` overrides).
- **Networking.** Shields no longer travel between players (they were
  `shared_grabbable`s worn on a shared mount slot). Each machine keeps a copy
  of the peer's shield on the peer's shield mount while connected
  (`remote_shield()`); `shared_player_health` routes hits to it and syncs
  shield damage by wear key as before (a constant key 1.0 per player:
  cumulative damage keeps adding across lives). Power-up uses and new lives
  are events on an `npc_action_window` (`<prefix>.shield_power_ups`): the
  peer hides that power-up for the same 30 s, applies it to its copy and
  plays the effect there; a new life (`drop_local` / `put_back`, called on
  death and respawn) resets the copy. Two players using the same power-up at
  once both get it. Fewer UDP channels than before (one window instead of a
  shared grabbable per shield).
- **Feedback** (`shield_recharge.mms`, new): five arcs of glow lines
  (annular segments) at heights from the hips to the head, radii 0.36 to
  0.58 m, turning at 2.8 to 5.4 rad/s in alternating directions, fading in
  fast and out over the last half; one camera-facing glow at the chest
  swelling from 15% to full size (1.1 m) and fading. Keyframes every 0.25 s
  with linear Transitions between orbit poses (under half a turn per step).
  One shared gaussian material (`keep_shared`); the effect removes itself
  at 2 s.

## Scenes

- Arena (`arena_shields`): Subway Station, Minimal Town (and headless),
  Sakura Twilight (simpler): built-in shields, power-ups at the old pickup
  positions (Subway: two blue by the armory, yellow by the upper launcher).
- Practice (`shield_pickups`, on stands): Truck Bed demo, Interceptor and
  Interceptor Glow and Path-finding Benchmark (`interceptor_range`).
- Target Practice: no power-ups; the built-in shield is given to
  `practice_health` and reset on death.
- Other examples have no damage, so the shield exists (default mount) but
  never shows.

## Not done / uncertain

- Untested: the MMS is unbuilt here. Watch for: `Transition.linear()` on a
  Transform, a Click on the device bubbling to its holder, `layers()` maps.
- Remote copies recover on their own timers, so a peer's view of your blue
  layer can lag a recovery step; hits are still decided against it. Sending
  the owner's layers periodically would remove the drift.
- Peers see the effect only for power-ups; recovery has no effect.

## AGENTS.md: oversized file

`characters/rooftop_player.mms` (about 730 lines) grew by the built-in
shield (about 15 lines). Proposed split: move the health, shield and HUD
assembly (`health_bar`, `shield_hud`, the built-in shield, hit zone and
overhead display) into `characters/player_vitals.mms`, returning
`{ health, shield, shield_meter, health_view, head_display, hit_zone }`.
No per-frame cost either way (construction only).

## Performance

No per-frame MMS work added: the effect is keyframed (8 steps), power-ups
are event-driven, and the action window's 50 ms pump already exists (it
idles when nothing is queued). The effect is about 31 splats in one
instanced draw while it plays.

## Validation

1. Subway Station, one window: the HUD shows SHIELDS when hit; shots drain
   it before health; it recovers 4 s after the last hit.
2. Click a blue power-up: the blue rings orbit you for 2 s, a glow swells
   and fades, the meter appears full, the device is gone and returns 30 s
   later.
3. Click the yellow one: yellow and light red rings; three bands
   (yellow, red, blue). Take hits: yellow empties, then red, then blue;
   recovery refills blue only.
4. Two windows: the other player sees your effect, the power-up vanish and
   return; shooting you drains your yellow then red then blue on both
   screens; dying resets your shield on both.
5. Truck Bed demo, Interceptor: power-ups on stands, same behaviour.

### HUD stacking

Center the blue and yellow fills at the same height, with yellow in front.
Make the magenta fill wider and taller so its charge shows around them.
Keep the existing show timer and stacked-HUD updates. When separating the
health and shield cases in `health_bar_tests.rs`, retain the shared clock
fixture and cover both XR and desktop layout paths.
