# Soft furnishing assets: pillows, blankets with lace, plush, foam

Date: 2026-12-10
Status: proposed. Epic: [tactile deformation](epic/tactile-deformation.md).
First user: the [puppy room](puppy-room-scene.md).

## Outcome

There are reusable MMS components for:

- pillows, including a heart pillow and a long bolster;
- a blanket or duvet, plus a folded throw;
- a mattress;
- stuffed animals: a puppy, a bunny and a bear to start.

Pillows and blankets have lace trim. Each asset is dense enough to dent
smoothly and carries a softness preset. All of them look right rigid, before
[the cache stage](contact-deformation-cache-stage.md) exists, so the room
can be built now.

## Mesh density

`R.cube()` and the built-in primitives have far too few vertices to dent. A
24-vertex cube can't squish. Soft assets need their own meshes:

- **Pillow:** a subdivided box "inflated" toward a superellipsoid, with
  pinched seams and corner points. About 1,500–3,000 vertices. Generated in
  MMS or by a Python generator like the existing
  `assets/models/generate-*.py`, then exported to `.glb`.
- **Mattress:** a rounded box at about 8 cm grid spacing on the top face only.
  Its sides can stay coarse.
- **Blanket:** the [cloth bake](cloth-settle-and-bake.md) output: the grid it
  settled on, at about 3–4 cm spacing.
- **Plush:** spheres and capsules (head, body, legs, ears), each subdivided
  and joined, or modelled in Blender. Seams are a toon line or a normal crease.

Keep each soft mesh one primitive where possible, so one contact list covers
it.

## Softness presets (starting values, to tune)

| Preset | depth | falloff | bulge | stretch | press / recover |
| --- | --- | --- | --- | --- | --- |
| `Soft.tissue()` (avatars) | 2.5 cm | 4 cm | 0.6 | 1.5 cm | 0.05 / 0.15 s |
| `Soft.foam()` (sofa and chair cushions, mattress) | 6 cm | 10 cm | 0.2 | 0.5 cm | 0.10 / 0.60 s |
| `Soft.stuffing()` (pillows) | 10 cm | 12 cm | 0.8 | 2 cm | 0.08 / 0.40 s |
| `Soft.plush()` (stuffed animals) | 4 cm | 5 cm | 0.7 | 2 cm | 0.05 / 0.20 s |
| `Soft.cloth_over(base)` (a blanket on a mattress) | base's | base's | 0.1 | 3 cm | base's |

Pillow softness is about 1.0 in the middle and fades to about 0.3 at the
seams. It's painted by distance to the seam, computed by the generator.

## Lace

Lace on a pillow's edge and a blanket's hem:

- **Lace is a cutout strip, not geometry.** It's a ribbon of quads along the
  hem with a tiling lace texture whose alpha is the pattern (scallops,
  eyelets, a floral repeat). It's drawn with the existing cutout path
  (`anime-cutout.frag`, which discards below an alpha threshold), so it needs
  no blending or sorting and works in both eyes. Geometric lace would be tens
  of thousands of vertices.
- **The texture is generated.** A script (like the other generators) draws a
  1024×256 tile: a scalloped edge, rows of eyelets and a simple floral motif,
  with mipmaps that keep the holes. That needs alpha-to-coverage, or a check
  that mip alpha doesn't fill the holes at a distance.
- **It deforms with its fabric.** The strip's vertices are part of the
  pillow's or blanket's mesh (the same primitive or the same instance), so it
  gets the same contacts. Its softness copies the hem's.
- **Colours:** white and pale pink. It's double-sided.

## Plush details

- Each plush has a few soft proxies for [sources](contact-deformation-sources.md):
  one for the body and one for the head.
- They're grabbable rigid bodies when held; while held, they're also squeezed
  by the hand (a hand contact).
- Eyes and nose are separate rigid primitives with softness 0, parented to the
  head bone or region so they ride the squish. That needs the eye to follow
  the dent: put it in a small skinned rig, or accept that it doesn't follow
  in the first slice.

## Components (proposed paths)

`assets/components/soft/`:

- `pillow.mms`, which exports `pillow(options)` taking size, colour, lace and
  heart;
- `blanket.mms`;
- `mattress.mms`;
- `plush_puppy.mms`, `plush_bunny.mms`, `plush_bear.mms`;
- `lace.mms`, which exports `lace_strip(points, width, material)`.

## Validation

- Each asset renders rigid in a test scene, with its vertex count logged.
- Lace holes stay open at 0.5, 2 and 5 m in XR, with no shimmer.
- Once the cache stage exists, each preset is pressed by a test sphere, and
  the depth and recovery match the table.
