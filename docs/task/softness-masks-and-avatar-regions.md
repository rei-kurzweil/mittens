# Softness masks and avatar regions

Date: 2026-12-10
Status: proposed. Epic: [tactile deformation](epic/tactile-deformation.md).

## Outcome

Each soft vertex has a softness from 0 (rigid) to 1, and the
[cache stage](contact-deformation-cache-stage.md) scales depth, bulge and
stretch by it. For a typical female body the most give is in the thighs,
buttocks, hips and upper arms. There's little in the waist, and next to none
in the head, face, hands and feet. Clothing follows the skin under it.

## Three ways to get softness

In order of preference once a custom model exists:

1. **A painted attribute.** A per-vertex `_SOFTNESS` float, painted in
   Blender. Blender's glTF exporter can write custom attributes whose names
   start with `_`, as long as attribute export is enabled. This is the
   precise option, and the one to ask of the custom model. The clothing must
   be painted to match the skin under it.
2. **A joint table.** In glTF, vertex groups are the skin's joints, so
   softness is `Σ weight_i × table[joint_i]` over each vertex's four
   influences. It needs no authoring and works on any rig with these joint
   names. It also gives the same answer for skin and clothing, because both
   are weighted to the same joints.
3. **Joint table plus bone-local filters.** Refines option 2. A filter keeps
   or fades a region by the vertex's bind-pose position along and around its
   bone. Examples:
   - only the upper 70% of `UpperLeg`;
   - only the back half of `Hips` below the hip joints (buttocks);
   - only the outer side of `UpperArm`.

   It's computed once at load, on the CPU.

All three produce the same thing: an 8-bit softness per vertex, uploaded once
per mesh resource and shared between instances.

## Mitten audit (`assets/models/mitten.glb`)

There is one skin (`Armature.003`, 142 joints) of VRoid-style `J_Bip_*` and
`J_Sec_*` bones. There are no painted masks and no softness attributes, and
only the face has morph targets (57).

| Primitive | Vertices | Dominant joints (vertex count) |
| --- | --- | --- |
| Body skin | 5,525 | Head 562, LowerLeg 350/349, UpperLeg 342/317, Hips 335, LowerArm 273/273, Foot 158/158, UpperArm 142/142, UpperChest 123, Chest 117 |
| Shorts (`Bottoms_01_CLOTH`) | 360 | Hips 206, UpperLeg 71/71, Spine 12 |
| Top (`Tops_01_CLOTH`) | 715 | Hips 155, UpperArm 94/94, UpperChest 89, Chest 82, bust and tops secondary joints |
| Hair | 20,755 + 840 + 700 | `J_Sec_Hair*` chains (secondary motion) |

What that means:

- **There are no dedicated fat-region groups.** `Hips` covers the buttocks
  and the hips, but also the lower belly and crotch. `UpperLeg` covers the
  whole thigh, down to above the knee. So the joint table alone is coarse,
  and the bone-local filters (option 3) are what separate the buttocks from
  the belly.
- **The shorts are close enough for sitting.** They're weighted to the same
  `Hips` and `UpperLeg` joints as the skin under them, so the table gives
  both the same softness. That's the "sit down and her shorts flatten on the
  seat" goal, with no custom model.
- **The shorts are only 360 vertices.** They will dent in large facets.
  Their silhouette on a seat will read, but close-up hand presses will look
  faceted. The body skin is dense enough on the thighs (about 330 vertices
  each). A custom model should subdivide the shorts.
- The top's `J_Sec_*TopsUpperLeg*` and `UpperArm*` joints are cloth secondary
  joints. Give them the same softness as the bone they hang from.

Proposed starting table for Mitten, to tune:

| Joints | Softness |
| --- | --- |
| `UpperLeg` (upper 70%), `Hips` (back, below the hip joints) | 1.0 |
| `Hips` (sides) | 0.8 |
| `UpperArm`, `J_Sec_*_Bust*` | 0.7 |
| `LowerLeg` (calf, back) | 0.4 |
| `Spine`, `Chest`, `UpperChest`, `LowerArm` | 0.25 |
| `Neck`, `Hand`, fingers, `Foot`, `ToeBase`, `Head`, face | 0.0–0.05 |
| `J_Sec_Hair*` | 0 (hair is grabbed, not dented; see sources) |

## For the custom model

Ask for:

- a painted `_SOFTNESS` attribute on the skin, with clothing painted to match
  (or a note that clothing copies the nearest skin vertex at load);
- denser topology in soft regions and on the clothing over them;
- the same joint names, so the table remains a fallback.

## MMS (proposed)

```mms
let mitten_soft_regions = SoftRegions.joints({
    J_Bip_L_UpperLeg = { softness = 1.0 along = [0.0, 0.7] }
    J_Bip_C_Hips = { softness = 1.0 side = "back" below_joint = true }
    J_Bip_L_UpperArm = 0.7
    // ...
}).attribute("_SOFTNESS")   // prefer the painted attribute when present
```

## Validation

- Headless: the joint table on a synthetic two-joint mesh gives the weighted
  sum. A filter fades along the bone. The painted attribute overrides the
  table.
- A debug view (a selected-glTF panel toggle) tints vertices by softness, so
  you can check the Mitten table by eye: thighs and buttocks bright, face
  dark.
