# Fluttershy and Rainbow Dash GLB exports

Source archive `revamped-flutterdash-sfw-rev-2.7z`. The archive contained no license or attribution notice to copy. The original archive and extracted source files have been retained.

Each pony has four compiled models, with the suffixes corresponding to the regular, alternate head, cow body, and combined cow body and alternate head variants. There is one GLB per compiled model. Each uses LOD 0, skin 0, and the first choice in each Source bodygroup. The GLBs include the skinned meshes, facial morph targets, and embedded textures. Source animation sequences, flex-controller rules, and runtime materials were not exported. The eye material uses a static iris projection on white sclera. The archive omits the shared eyelash, eyebrow, eyelens, teeth, and tongue materials, so those surfaces use approximate materials.

To run the conversion from the extracted archive directory with Blender 5.3:

```sh
blender --background --factory-startup --python-exit-code 1 --python export_ponies.py
```

To export one model, append `--` followed by its filename stem, for example `-- revamped_fluttershy_dash`.

Format references consulted for the converter include the [Source SDK Studio model layout](https://github.com/ValveSoftware/source-sdk-2013/blob/master/src/public/studio.h), the [Source SDK VTX layout](https://github.com/ValveSoftware/source-sdk-2013/blob/master/src/public/optimize.h), and [SourceIO’s documentation in code for v49 flex records](https://github.com/REDxEYE/SourceIO/blob/master/library/models/mdl/structs/flex.py).
