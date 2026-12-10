# Puppy room: a pink princess bedroom demo

Date: 2026-12-10
Status: proposed, built up slowly. Epic: [tactile deformation](epic/tactile-deformation.md).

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
