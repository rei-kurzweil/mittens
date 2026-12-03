# Splat vantage bakes: record glow splats from declared vantage points

Date: 2026-12-03

Status: proposed. The Subway Station's portal bake
(`src/engine/graphics/vulkano_subway_portal_bake.rs`) is the hand-written
first case: three views (east, west, back portal) with their cameras and
openings hard-coded in Rust next to copies of the layout's numbers.

## Outcome

Any scene can declare where a view should be baked into glow splats, and
one bake command records all of them. Typical uses: the outside seen
through a tunnel portal, a window, a doorway to an unloaded room, a far
vista standing in for geometry that isn't loaded (a cheap LOD for a
region). Many per scene, so declaring one must be a few lines of MMS.

## Shape

- **Declaration (MMS):** a `SplatVantage` component (or a plain helper in
  `assets/components/splat_vantage.mms` producing one) giving:
  - `id` (where its splats are stored and looked up);
  - the camera: position and look direction (or a look-at point), fov;
  - the opening: a rectangle (centre, size, facing) the splats lie on;
    cells whose rays miss it are dropped;
  - grid size and resolution (defaults 16 x 16 cells, 192 px);
  - what to hide while capturing (names or a group: dark films, the glow
    itself) and what to force loaded (LOAD_EVERYTHING today).
  The scene keeps its splats under the declaration: the helper reads the
  baked data (if any) and builds the glow points with one shared glow
  material per vantage, so fading stays the scene's choice.
- **Storage:** one generated MMS data module per scene
  (`<scene>.splats.mms` beside it, or `assets/baked/<scene>/splats.mms`),
  `{ <id> = [[x, y, z, radius, r, g, b], ...] }`. Regenerated whole;
  never edited by hand. A vantage with no data falls back to nothing (or a
  declared placeholder colour).
- **Bake (Rust, test-only or a CLI flag):** load the scene with a bake flag
  (the scene's own switches read it: films off, glow off, everything
  loaded), settle, wait for custom shaders, then for each declared vantage
  render one offscreen eye, read it back, average into cells, intersect
  each cell's ray with the opening, write splats. Orientation (rows
  flipped, columns mirrored) is a property of the readback path: decide it
  once from a known test pattern, not from scene content (the sky-is-blue
  heuristic fails over the sea).
- **Selection:** `bake_splats <scene> [ids...]` so one vantage can be
  re-baked without the rest.

## Performance

- Runtime cost is only the splats drawn: the existing splat base, one
  material per vantage, a few hundred quads each; vantages hidden (scale 0)
  when faded out, as now. No per-frame MMS work beyond the scene's own fade
  tick.
- The bake renders each vantage once; reuses one offscreen image and
  readback buffer.

## Slices

1. Move the Subway Station's three views to declarations (data from the
   layout, not Rust constants); generic bake replaces
   `bake_subway_portal_views`; same output as today.
2. Orientation from a test pattern; per-id selection; per-vantage grid.
3. Other scenes: windows and vistas (e.g. Sakura Twilight), and a far
   region stand-in tied to the room graph's unloaded rooms.

## Validation

Bake the Subway Station both ways and compare splat counts and colours;
captures saved as PNG per vantage; a unit test for cell/opening
intersection and the data module round trip.
