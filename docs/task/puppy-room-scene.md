# Puppy room: a pink princess bedroom demo

Date: 2026-12-10
Status: slice 1 (room, hall, windows, door, street) and a rigid bed built
2026-12-10, unbuilt and unrun here (see **Built** below). Built up slowly. Epic: [tactile deformation](epic/tactile-deformation.md).

## Outcome

A new example, `examples/puppy-room.mms`: a pink princess bedroom for testing
tactile deformation on bodies (avatars) and on furniture, pillows, blankets
and stuffed animals. Each slice is playable on its own, and soft deformation
is switched on per item as the engine work lands.

## What's in it

- **The room:** a pink princess bedroom about 6 × 5 m with a 3 m ceiling:
  - soft pink walls with a white wainscot;
  - a warm wooden floor;
  - a white ceiling with crown moulding.
- **Three windows** with [layered golden glow](puppy-room-window-glow.md),
  too bright to see much through. Beyond: a light pink and gold sky,
  golden-green grass and cherry trees, mostly hidden by the glow.
- **Sheer canopy drapes at each window:** [cloth bake](cloth-settle-and-bake.md),
  pinned to rods.
- **The bed:** a frame, a mattress (foam), pillows with lace (stuffing), and a
  blanket with a lace hem (baked cloth, later soft). See
  [soft furnishing assets](soft-furnishing-assets.md).
- **A wooden dresser:** drawers, round knobs and a mirror on top. It's rigid.
  The drawers could open later (hinge or slide grab).
- **Stuffed animals:** a puppy, a bunny and a bear, on the bed and the floor.
  They're grabbable and squeezable.
- **A kennel** (a puppy bed-house):
  - a cushion inside (foam);
  - a sheer canopy draped over it from a crown ring (cloth bake);
  - fairy lights along the canopy's edge.

  The fairy lights are a glow cluster along a line
  ([glow splats](glow-splat-material-base.md), `glow_line` or `glow_point`
  per bulb, with a gentle twinkle from animated intensity).

## Built (2026-12-10, unbuilt here)

`examples/puppy-room.mms`, from `assets/components/rooms/puppy_room/`:

| Module | What |
| --- | --- |
| `puppy_room.mms` | The layout and assembly. Built with the windows facing -z and the hall at +z, then turned a quarter so the hall spawn faces the door (players spawn facing -x). |
| `shell.mms` | The room: 6 × 5.5 m, 2.7 m high, light pink walls, white baseboards and ceiling. Floor: golden planks 1.2 × 0.14 m, each row offset half a plank like bricks, 4 mm seams over a dark underlay, about a third stained darker (fixed noise). The hall: beige, 1.4 m wide, with one ceiling light (a point light reaching 7 m) fading to near black both ways. Left of the door it runs 3 m (4.4 m to its end wall), then turns left, away from the room, for 7.5 m. Right of the door it runs 10 m, then turns right, away from the room, into a 12 m leg that lightens toward the pool rooms at its end (a warm point light 0.8 m from the end, reaching 10 m). The left end is a plain dark wall. Also `puppy_surface(rim)`: anime shading with a gradual ramp (0.05 to 1.3) and a 0.35 rim; the hall uses a 0.12 rim so its ends stay dark. |
| `windows.mms` | Three windows (1.1 × 1.35 m), each with a wooden plus making four panes, white casings and a sill. Glow and lights per [the window glow](puppy-room-window-glow.md). A collider fills each opening. |
| `door.mms` | The door at the hall: hinged at its left jamb, swinging into the room, starting 0.3 rad open, grabbable. Its light in the hall: an annular-sector glow on the floor plus a Gaussian patch on the hall's far wall, both reshaped from the hinge angle. They're hidden when the door is shut. Synced over multiplayer on `puppy_room.door` (below). |
| `bed.mms` | The princess bed, on the left as you enter, its headboard against the left wall. It has an arched white headboard with a pink tufted panel, four posts with ball finials, white sheets, a pink blanket over the foot two thirds with the sheet folded back, and five pillows against the headboard (three large, two small pink ones in front). Pillows are ellipsoids for now. It has a collider for sitting. |
| `bears.mms` | Three teddy bears (`assets/models/teddy_bear.glb`, tinted on load since the model has no materials, sharing one material: the room's anime ramp with a full-strength rim) sitting against the door wall in the window light: a white 0.5 m and a dark brown 0.42 m pair under the right window's patches, turned toward each other, and a mid brown 1 m bear under the left window's. Leaning back 0.12 rad. No colliders yet. |
| `outside.mms` | One storey down: a sky (the twilight sky's material, from gold at the horizon to light pink) and golden-green ground, always drawn. Then a suburban street across the front, two houses across it, and the street turning right to the left, running away, then right again behind the left house. Three more houses stand along that bend, and five cherry trees. All unlit flat colours, so the room's lights don't need to reach outside. |
| `pool_wing.mms` | Two pool halls (`rooms/indoor-pool.mms` with `roof = false`, `slide = false`, the front one with `back_doorway`), 8.2 × 17 m with 6 m walls, back to back at the right leg's end, built the first time each loads (so the water's cube reflection bakes once drawn). The water is the fountain pond's (`pool_cube_water({ waves = true })`: a tessellated grid on `MaterialBase.wave_grid()` shaded by `pond-water.frag`, reflective from above). A golden spot light 4 m over each open top stands for the sun, and the sky turns bright gold (`outside.set_golden`) from the leg on. The leg's end shows the pools as glow splats in three bloom-like layers: 16 × 16 across the opening, 8 × 8 0.5 m into the leg, 4 × 4 1.2 m in, each larger and fainter, coloured as a sketch of the view. They're drawn only from the halls, brighter the closer you are (1.6 at the opening down to 0.25 at 14 m). Boxes fill the pool doorway's sides around the narrower leg. |

**Outside level of detail:** the street, houses and trees are drawn
(`set_rendered`) only while the local player's movement root is in a zone
1.5 m deep along the window wall, inside the room. The windows are all in one
line, so one zone covers them. Drawing is switched, not loading: they're
built at start.

**The door's light:** the fan's source is 1.6 m inside the room, behind the
door. The fan runs from the ray past the door's free edge to the far jamb. Its
inner radius starts just past the doorway, and the far wall hides the outer
part.
- While someone here holds the door (GrabStart to GrabEnd), the frame tick
  reads the hinge angle and reshapes the light when it changes. It sends the
  angle at up to 20 Hz, then 5 more times after release.
- A received angle sets the hinge and reshapes the light, unless this side
  is holding the door. Each side sends its angle 5 times when a peer joins.
- There's no hinge-changed event in the engine (`hinge_grab` turns the hinge
  without one), so the held-door tick is the listener. Unheld, the tick
  returns at once.

**Multiplayer:** no flags hosts, as in the other scenes. Gameplay ports are
7051 (host) and 7052 (client). `peer_players` handles the other player; the
door connects through its `on_connect` hook.

**Test:** `src/scripting/puppy_room_tests.rs` (headless, desktop) checks:
- the parts, the wall patches and the 3 beam lights are built;
- the door's light is shown while the door is ajar;
- the outside detail is hidden at start;
- the floor is under the room's middle;
- the ajar door blocks the doorway's middle from the spawn.

Not yet checked by eye: the plank look, the glow's strength, the wall
patches' brightness, the hall's falloff, the house layout seen from the
windows, and which way players face at spawn.

### Room graph

`puppy_room.mms` builds a room graph (`assets/components/room_graph.mms`,
load distance 1): `puppy_room` – `hall` (the door's hall and its left leg) –
`hall_right` (the leg to the pools) – `pool_front` – `pool_back`. Each draws
its own parts; the door draws with the room and the hall, the pool collar
with the leg and the front pool. Collision stays everywhere. It starts in
`hall`. The outside's houses join later as their own room; for now they keep
the window-strip zone.

The Panels dock (`player_dock`) stands in the hall's left leg, the dead end beside the spawn, facing its end (`layout.dock_at`).

Next for the pools: the armory crates.

## Player

Spawn with `make_rooftop_player` (`characters/rooftop_player.mms`), as the
other examples do. The Mitten avatar is the body under test. Desktop and XR.
In multiplayer it's a scene for two players touching each other and the
furniture: follow [the multiplayer how-to](../how_to/multiplayer.md) for
ports.

## Slices

Each is a commit or two, buildable and runnable:

1. **The shell.** Walls, floor and ceiling. Three window openings with a
   bright emissive pane and the [glow layers](puppy-room-window-glow.md). The
   sky, grass and trees beyond. Basic lighting. Spawn.
2. **The bed.** The frame and a rigid mattress, pillows and a blanket, from
   the asset components with lace. Static colliders so you can sit and lie on
   it.
3. **The dresser.** A wooden box frame with three drawers, knobs and a top
   mirror (the existing planar reflective base, or a plain glossy panel at
   first).
4. **Plush.** The puppy, bunny and bear as grabbable rigid bodies.
5. **The kennel.** The house, its cushion, the fairy lights and a
   placeholder canopy (a cone).
6. **Cloth.** Bake the window drapes, the kennel canopy and the blanket.
   Replace the placeholders.
7. **Soft on.** As the [cache stage](contact-deformation-cache-stage.md)
   and [sources](contact-deformation-sources.md) land:
   - a test sphere you can move, pressing a pillow;
   - hands squeezing plush;
   - sitting on the bed: mattress and shorts;
   - lying on the blanket;
   - two players touching.

## Components (proposed paths)

- `assets/components/rooms/puppy_room/`:
  - `shell.mms`, `windows.mms`, `bed.mms`, `dresser.mms`, `kennel.mms`;
  - `puppy_room.mms`, which assembles the room and returns spawn points and
    the soft items.
- Soft assets in `assets/components/soft/` (see the assets ticket).

## Palette

| Use | Colour |
| --- | --- |
| Walls | pale pink (0.98, 0.84, 0.89) |
| Wainscot, trim, bed frame | warm white (0.98, 0.95, 0.93) |
| Floor, dresser | honey wood (0.72, 0.50, 0.32), with darker grain lines |
| Bedding | blush (0.97, 0.78, 0.85), with white lace |
| Accents | rose (0.93, 0.55, 0.70) and gold (0.98, 0.82, 0.45) |

Use `anime_surface` shading for the room, consistent with the other scenes.

## Validation

- Each slice runs on desktop and in XR. The GTX 1080 holds 90 FPS in XR
  through slice 6. Record `MITTENS_PROFILE=1` frame times after slices 1, 6
  and 7.
- Collision: you can sit and lie on the bed. You can't walk through the
  dresser or the kennel.
- Slice 7 follows the validation lists of the deformation tickets.
