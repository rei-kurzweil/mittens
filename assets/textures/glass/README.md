# Glass textures

| File | Generator | Use |
|---|---|---|
| `cartoon-glass-matcap.png` | `python3 scripts/generate_glass_matcap.py` | `cartoon_glass()` (`assets/components/materials/cartoon_glass.mms`, shader `assets/shaders/glass-matcap.frag`): sampled by the reflected view direction, so flat panes show soft diagonal streaks that slide as you move. Pale sky over darker reflected ground, two streaks; tinted with C.rgba. |
