# Puppy room: layered window glow and the view beyond

Date: 2026-12-10
Status: built 2026-12-10, unbuilt and unrun here (`rooms/puppy_room/windows.mms`,
`outside.mms`). Part of the [puppy room](puppy-room-scene.md), slice 1.

## As built (2026-12-10)

Changes from the plan below, after the maintainer's notes:

- **A plus of wood in each window** makes four panes. Each pane gets its own
  five-layer god ray, so there are 3 × 4 × 5 = 60 halos in one draw: four
  rounded-square rays fanning out of each window. Layer 0 sits in the wall
  behind the plus, so the bars cut it cleanly. Layers 1–4 step into the room
  (0.22 m apart), each larger, 5 cm lower and fainter (alpha 0.85, 0.47,
  0.26, 0.14, 0.08). There's no emissive pane: the openings are open, and the
  glow washes out the view.
- **Golden patches on the wall across the room** (the door wall), four per
  window: flat Gaussian rounded rectangles on the wall, one per pane, each
  the pane scaled 1.15× outward from the wall's middle and 0.35 m lower,
  with a 0.14 m soft edge (alpha 0.42, one shared material).
  - The first build used 12 narrow spot lights instead. They looked good, but
    a spot cone is round (the shaders test only the angle from its axis), so
    a rounded-rectangle patch would need a second axis and a shape packed
    into every lit shader's light struct. With no shadows, nothing would
    split a window's light by the plus either.
  - The middle window's patches would hang in the doorway, so they're left
    out: that light leaves through the door (the hall spill, door.mms).
- **Shafts of light from each pane to its patch**: `sun_rays`
  (`assets/components/sun_rays.mms`), 8 rays per pane, 96 in one draw.
  Off by default: set `SHOW_RAYS = true` in `windows.mms`.
  - Each ray is one Gaussian ellipse, 10 times longer than wide, that turns
    about its axis to face the viewer (`glow_ray` under
    `glow_ray_material`, `assets/shaders/splat-ray.frag`).
  - Rays start from random points on the pane and head within a small angle
    (±0.05 rad across, ±0.04 up) of the pane's aim at its patch, so the shaft
    widens as it goes. They're 1.8 m long (±20%), centred anywhere from
    0.9 m out to 0.9 m short of the wall, and fade to 0.45 of their alpha
    (0.22) toward the wall.
  - `sun_rays` takes any rectangle, count, angular range, length and
    aspect, with a seed so the same spec gives the same rays.
  - `randomness` (0–1): 0 lays rays out evenly (a grid, or even steps round
    the edge), each tilted within the spread in proportion to where it starts
    so the shaft fans cleanly; 1 scatters them. `outline` (0–1) is the share
    of rays starting on the rectangle's edge. The room uses 1 and 0
    (`RAY_RANDOMNESS`, `RAY_OUTLINE`).
- **One spot light per window** (`puppy_room_window_beam_i`) along the same
  path, wide (0.17 rad, penumbra 0.7, intensity 8), for whatever stands in
  the beam. Its reach ends 0.2 m short of the door wall, so it leaves no round
  patch there and nothing reaches the hall.
- Each window also has a short warm fill (a point light, 2.8 m).
- The view beyond is a street with houses
  ([puppy room](puppy-room-scene.md#built-2026-12-10-unbuilt-here)), drawn
  only near the windows.

## Outcome

Each of the three windows pours golden light into the room. It's a slightly
volumetric glow of five Gaussian layers, each further into the room, larger
and fainter than the last. Through the glass it's too bright to see much,
just a hint of:

- a light pink and gold gradient sky;
- golden-green grass;
- a few cherry trees.

## The glow

It's built from what exists. `gaussian_glow_material` and `glow_rect` in
`materials/glow_splat.mms` give analytic Gaussian halos on octagons, additive
and depth-tested. All halos sharing one material form one instanced draw.

Per window (opening `w × h`, facing into the room along `+n`), layer `k` from
0 to 4:

| | Formula | k = 0 → 4 |
| --- | --- | --- |
| Offset into the room | `0.06 + 0.22·k` m | 0.06 → 0.94 m |
| Size | `w·(1 + 0.18·k) × h·(1 + 0.14·k)` | |
| Glow radius | `0.10 + 0.08·k` m | |
| Colour | warm gold fading toward peach: (1.0, 0.86, 0.55) → (1.0, 0.80, 0.62) | |
| Alpha | `0.85 · 0.55^k` | 0.85, 0.47, 0.26, 0.14, 0.08 |

That's 15 halos in one draw. Keep them out of raycasts
(`Raycastable.disabled()`), as the module asks.

Behind the layers, the pane itself is a bright emissive panel
(`emissive_surface`), so bloom blows it out and the scenery is only vaguely
visible.

Optional: a faint `glow_cone` from each window down toward the floor, for a
shaft of light.

## The view beyond

Keep it cheap, since it's mostly hidden:

- **The sky:** a large quad or half-dome about 15 m outside, with a vertical
  gradient from light pink at the top (0.99, 0.86, 0.90) to gold at the
  horizon (1.0, 0.88, 0.62). Reuse `kawaii_twilight_sky_material` if its
  inputs can be pushed to these colours, or a two-colour gradient fragment if
  not.
- **The grass:** a flat strip of golden-green (0.70, 0.78, 0.38), or
  `cartoon_grass` at low density.
- **Trees:** 3–5 `sakura_tree` instances (`plants/sakura_tree.mms`) at 6–12 m,
  built at a low branching depth. They never get closer or further, so no LOD.

All of it is outside the room's walls and seen only through the windows, but
it's drawn whether or not a window is in view, so keep its vertex count well
under the room's.

## Performance

Fill rate is the cost: large additive halos overlap in VR.

- Measure with the player standing right in front of a window, where the
  layers fill the view. Record the frame time with 5, 3 and 1 layers on the
  GTX 1080 in XR.
- If 5 is too much, merge layers 3 and 4.
- The Android renderer is out of scope here.

## Validation

- From the room's centre, the three windows glow gold, with a visible falloff
  into the room and no hard edges at the halo octagons.
- The sky, grass and trees read only faintly through the windows.
- Frame times as above.
