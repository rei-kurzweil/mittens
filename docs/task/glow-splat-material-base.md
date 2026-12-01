# Glow splats: hand-authored glowing points, lines and rectangles

Date: 2026-12-01

Status: proposed, not implemented. Desktop renderer. The Android design is
[`android/docs/task/glow-splat-material-base.md`](../../android/docs/task/glow-splat-material-base.md);
this ticket uses the same shading and blending and settles its authoring
and desktop-parity questions. Adding the base to the Android renderer still
needs its own approval there (AGENTS.md).

## Scope (maintainer, 2026-12-01)

Glow for things placed by hand in a scene, not reconstructed Gaussian-splat
captures:

| Shape | Use |
|---|---|
| Point | Lamp, bulb, LED, a star |
| Line | Neon tube, light strip, the edge of a sign |
| Rectangle | Lit window, screen, a glowing panel |
| Cluster | Many small points scattered inside one of the shapes above: fairy lights along a line, sparkles over a panel, a dust of points around a lamp |

Each shape is either one soft halo (a point, line or rectangle) or a cluster
of small halos inside it.

## Authoring

A `Glow` component on a transform node holds one shape; the node's
transform places, orients and scales it. The halo's look comes from a
material whose definition uses the new base:

```mms
let glow = MaterialDefinition.new(MaterialBase.splat())
let warm = Material(glow).inputs({ color = [1.0, 0.62, 0.3] intensity = 2.5 })

T.position(0.0, 2.4, -3.0) { Glow.point(0.15) { warm } }
T.position(-1.0, 3.0, -3.0) { Glow.line(2.0, 0.05) { warm } }
T.position(2.0, 1.6, -2.9) { Glow.rect(1.2, 0.8, 0.1) { warm } }
T.position(0.0, 3.2, -3.0) {
    Glow.line(4.0, 0.03).points(24).seed(7) { warm }   // fairy lights
}
```

- `Glow.point(radius)`, `Glow.line(length, radius)` along local X,
  `Glow.rect(width, height, radius)` in local XY.
- `.points(count)` turns the shape into a cluster of `count` halos placed
  inside it (on the line, over the rectangle, within a sphere of `radius`
  for a point); `.seed(n)` makes the placement repeatable; `.point_radius(r)`
  sets each small halo's size.
- One node per shape keeps scenes editable in the editor and the inspector.
  A cluster is still one node, so a thousand sparkles are one component.
- Shape changes (radius, count, seed) rebuild that node's records only.

## Rendering (desktop)

- **Base.** `MaterialBaseKind::Splat` owns the vertex stage, as the
  billboard bases do ([billboard bases](billboard-material-base.md));
  authors may supply a fragment through `MaterialDefinition(...).fragment`,
  and each shape has a default falloff, so a plain glow needs none.
- **Records.** Every halo is a record (centre or endpoints or corners,
  radius, colour, intensity, shape) in one storage buffer per definition.
  The vertex shader builds each quad from the record (`gl_InstanceIndex`)
  and its corner (`gl_VertexIndex`), with no vertex buffer. The buffer keeps
  its capacity and uploads only changed ranges; no per-draw allocation or
  descriptor churn.
- **Draws.** All halos sharing a definition are one instanced draw.
- **Bounds.** Tight quads: an oriented quad around a line or rectangle
  expanded by its radius, a view-facing square for a point. Halos sit a few
  centimetres off their surface toward the viewer to avoid z-fighting.
- **Blending and pass.** Additive (`One`, `One`), depth test on, depth write
  off, culling off, no sorting: additive glow commutes. Drawn after opaque
  geometry and before sorted transparent geometry, so glass in front of a
  glow still shows it. No new attachments or passes.
- **Bloom.** Splats are not fed to the emission extraction pass: they are
  already the glow. A scene can still use bloom for other emissive surfaces.
- **XR.** Each eye uses its own camera UBO, as the other bases do.
- **Size.** Clamp a halo's on-screen radius and fade halos very close to the
  eye: fill is the expected cost, not halo count.

## Occlusion

A halo is depth-tested at its own depth, so geometry in front hides it. It
reads as light scattered in the air near the source, not lens bloom, and
doesn't bleed over the edges of what is in front.

## Out of scope

- Reconstructed Gaussian-splat scenes, spherical harmonics, sorted
  over-blending (an over-blend definition is rejected with an error).
- Triangles and arbitrary meshes as glow shapes.
- Light cast onto surrounding surfaces (use lights or baked colour).
- HDR targets, tone mapping, lens glare, occlusion queries.

## Slices

1. Base, pipeline and records: `Glow.point` with the default fragment, one
   instanced draw per definition.
2. `Glow.line` and `Glow.rect` with oriented bounds.
3. Clusters: `.points`, `.seed`, `.point_radius`.
4. Custom fragments with per-halo inputs; inspector support for `Glow`.

## Validation

- A test scene with one of each shape and a 1,000-point cluster: each
  definition is one draw (render stats); a box in front hides a halo; two
  overlapping halos add; pipeline and buffer counts stay stable across
  frames; an over-blend definition is rejected.
- GPU time on the GTX 1080 for 0, 100, 1,000 and 10,000 small distant halos
  (vertex cost) and one halo filling most of the view (fill cost, with and
  without the radius clamp).
