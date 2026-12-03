# Subway Station: the upper line out the back, a solarpunk cliffside, a small town

Date: 2026-12-03

Status: slices 1 to 3 landed 2026-12-03, unbuilt: cartoon glass and rock;
the back portal (hole in the slanted back wall, the tunnel's dark end, the
mouth, frame and a fading film); the coast (sea placeholder, rock cliffs,
headlands), the trestle and track to the town's headland, its platform and
buffer stop (subway_back_line.mms); the ocean shader (ocean.frag,
ocean_material: swells and ripples bending an analytic sky, sun glow and
glint). Slice 8 (back portal splats) landed 2026-12-03, unbaked: the bake's
third view and the scene's back glow. Next: vines, the dawn sky, the town's
buildings; generalising the bake: docs/task/splat-vantage-bakes.md.

## Outcome

The upper line runs on from the upper station, away from the plain:
underground for a stretch (dark), then out of a portal on the mountain's far
side into golden dawn light, onto a coast of cliffs: the line runs across
the cliff face on steel trusses hung with vines, the ocean below and beyond,
to a small town: a platform and a few flat-roofed buildings with big
front windows (a hospital with a + sign, a store, a gas station with two
pumps and a small convenience store with a glass front door).

## Geometry notes

- The mountain's top, side and back faces are turned by `mountain.slant`
  (0.1 rad) about the cliff's top edge (y = top, z = 0) (`slanted` in
  subway_loop_terrain). Where the upper line (rail y 7 and up) meets the back
  wall, the wall stands about 1.2 m north of z -90 (world z ~ -91.2 at
  y 7). The hole is cut in the slanted frame (the wall's own coordinates)
  and the tunnel extends to meet it.
- The upper line is about 10 m above the plain (y -3), so outside it runs on
  trusses along a cliff (rock) that drops away beside it; the town sits on a
  shelf at the line's height.
- Walking out of the portal leaves the deep zone, so the outside draws and
  the station hides, as at the front portals. The town is outside.

## Slices

1. **Glass and rock.** A cartoon glass material: a matcap sampled by the
   reflected view direction (`glass-matcap.frag`), so flat panes show soft
   diagonal streaks that slide as you move; its matcap generated
   (`scripts/generate_glass_matcap.py`). A rock texture generator
   (`scripts/generate_rock_texture.py`) and a `rock` ground surface kind.
   Train windows try the glass.
2. **The back portal.** Remove the tunnel light near the back (dark
   stretch), extend the upper tunnel to the back wall, cut the hole (slanted
   frame), concrete frame, a dark film inside it like the front portals.
3. **Cliffside and trusses.** A rock cliff falling away beside the line,
   steel trusses (repeated bays) carrying the track to the town, the track
   continuing on them.
4. **Vines.** Hanging from the trusses: curved strands (helix_tube pieces)
   with leaf cards, combined per bay, a few lengths and sways (static first;
   SecondaryMotion only if cheap).
5. **Dawn sky.** A golden dawn set of sky inputs (sun low, warm horizon) for
   when you're out the back: switch the sky material's inputs when entering
   a back-region zone and back when leaving (events, no per-frame work).
6. **The town.** Platform and buffer stop; flat-roofed buildings with big
   glass fronts: a hospital (+ sign), a store, a gas station canopy with two
   pumps, a convenience store with a glass door.
7. **Ocean.** Below the cliffs to the horizon: no planar reflection; a
   water shader with an analytic sun reflection (a glint path toward the low
   dawn sun from the view and sun directions), gentle wave normals, a
   horizon fade into the sky.
8. **Back portal splats.** The bake (vulkano_subway_portal_bake.rs) gets a
   third capture on the upper track looking out of the back portal, with
   splats on that opening's plane (portals so far face along x); the scene
   adds the back portal's dark film and glow. Bake with the dawn sky.
