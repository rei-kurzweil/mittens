# Set up the Flandre Scarlet avatar

Download the latest model from the [Flandre Scarlet distribution page][download].
Keep the author's terms with your local copy. The model and its conversions
stay local under the author's redistribution terms.

Export the model to GLB with Blender. Keep the skeleton, textures, materials,
and Japanese joint and morph names. Place the GLB at
`assets/models/local/third_party/flandre_scarlet/flandre_scarlet.glb`.

If your conversion gives all 57 morphs a default weight of 1 and accumulates
their offsets, keep that export separately and run the following command from
the repository root to recover the blink and mouth targets.

```sh
python3 tools/models/repair_flandre_glb.py /path/to/original.glb \
  assets/models/local/third_party/flandre_scarlet/flandre_scarlet.glb
```

Open **Avatar** in a multiplayer example and select **flandre**. Each peer
needs the GLB at the same local path to display the avatar.

[download]: https://3d.nicovideo.jp/works/td92128
