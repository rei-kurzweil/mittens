# Starter facial emotes

Status: proposed for review. The [emote wheel task](../task/emotes-and-emote-wheel.md)
tracks implementation.

## Proposed wheel

Start with VRoid Studio's six base expressions. Label the softer smile
**Smile** to distinguish it from the broader **Happy** expression. The
proposed order runs clockwise from the top.

| Slot | Wheel label | VRoid GLB morph target | Corresponding VRM 1.0 preset |
| --- | --- | --- | --- |
| 1 | Happy | `Fcl_ALL_Joy` | `happy` |
| 2 | Smile | `Fcl_ALL_Fun` | `relaxed` |
| 3 | Surprised | `Fcl_ALL_Surprised` | `surprised` |
| 4 | Neutral | `Fcl_ALL_Neutral` | `neutral` |
| 5 | Sad | `Fcl_ALL_Sorrow` | `sad` |
| 6 | Angry | `Fcl_ALL_Angry` | `angry` |

**Neutral** plays the avatar's authored neutral expression. Clearing an emote
releases its morph weights and restores the avatar's usual face drivers.
Keep those actions distinct. If Neutral turns out to look too similar to the
idle face in the mirror, review whether to use that slot for a different emote.

## What the avatars contain

The checked-in [Bisket](../../assets/models/bisket.glb),
[Mitten](../../assets/models/mitten.glb),
[PC Rei](../../assets/models/pc-rei.hoodie.glb), and
[Lumae](../../assets/components/characters/lumae/lumae.glb) GLBs all list
these six exact labels in the face mesh's `extras.targetNames`. All six
have nonzero position deltas and zero default weights in each inspected
face mesh, including Neutral. The GLBs have no VRM expression extension.
This confirms the targets are present. Their appearance and intensity still
need a mirror preview.

VRoid Studio documents the same six options in its Photo Booth. VRM 0.x
standardized `neutral`, `joy`, `fun`, `angry`, and `sorrow`. VRM 1.0
renamed Joy, Fun, and Sorrow and added a standard Surprised preset. A VRM
preset can bind several targets, so preset names and GLB target labels are
separate identifiers. [VRoid Photo Booth](https://vroid.pixiv.help/hc/en-us/articles/900006969003-I-want-to-know-more-about-the-parameters-in-Photo-Booth) ·
[VRM migration notes](https://vrm.dev/vrm1/expression/) ·
[VRM 1.0 expression spec](https://github.com/vrm-c/vrm-specification/blob/master/specification/VRMC_vrm-1.0/expressions.md)

## First playback pass

- Each emote drives the weight of its whole-face target. Keep the emote's
  identity separate from the avatar's target label so other avatars can map
  the same emote to their own face. The [MMS preview](../../examples/emote-wheel.mms)
  writes exact imported labels through `set_morph_weight`.
- Preview each target at full weight, then tune strength if needed. When
  switching or clearing an emote, release the outgoing weight. Include
  blinking and speech in the mirror check because separate eye and mouth
  targets can deform vertices also affected by the whole-face target.

Review the six labels and order, especially whether Smile and Happy read as
different expressions and whether Neutral earns a slot.
