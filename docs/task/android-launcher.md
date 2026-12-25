# Android launcher (headset home screen)

Status: the launcher runs on the Focus 3. The headset report confirmed that
the renderer returned to the launcher after rejecting `examples/puppy-room.mms`
because a surface had no custom material. Open the Android entry via the
Puppy Room pin.

A launcher build of Mittens Host opens a home scene with a file browser over
MMS files pushed to the headset. Launching a file replaces the running scene;
holding the left menu button returns home from any scene. No PC connection is
needed (the LAN shell in [mitten-droid shell](../how_to/mitten-droid-shell.md)
still exists separately).

## Authored pins

**Pinned Files** sits beside the file browser. It starts with Dreams of Fountains,
Puppy Room, Mitten First Person, Sakura Lean, Sakura Collision, and LAN Shell
when their scripts are present. Click a card to launch it. Edit
`assets/components/mitten_droid/launcher_shortcuts.mms` to change the starter
list or order.

Grip a filename to lift a card. Hold it against the panel and release a tack
through both faces to pin it in the next grid slot. Pull the tack out to remove
the pin. Home restores personal pins and remembers starter pins you remove.
Legacy saved pins are read from `.config/mittens/launcher-pins.json` in the
app-specific project folder and reflow into the grid.

Grip pickup and tack placement run in MMS. `UI.file_card` and
`UI.file_card_grid` provide the native card and wrapping geometry. The browser
reuses the card geometry in its twenty-cell pool. Both use the same page icon
meshes, font sizing and label wrapping.

## Theme

Open **Theme** in the launcher dock to choose Light or Dark. Home saves the
choice in `.config/mittens/launcher-settings.json` and defaults to Light.
Each theme supplies a sky, ambient light and directional light. The cloud banks
share one custom surface material and octagon mesh on the existing alpha path.

When splitting launcher coverage out of the file-browser tests, retain the
end-to-end checks for the pinned file panel, persistence, and changing theme
from the dock. Reuse the browser's file tile for a pin. Keep mesh keys shared,
leave browser pagination unchanged, and check wrapping, drop, removal and
restoration without rebuilding the grid per frame. Check that switching themes
keeps the cloud geometry in place and leaves the inactive sky out of the draw lists.

When splitting the fountain world asset, keep pond water and reflection
setup separate from platform layout and batching. Validate the same platform
and truss draw batches on desktop and the Android pond's single wave-grid
draw with zero capture passes. When splitting the sunrise asset, keep the
sky factory, its inputs and disc together apart from the plateau and ranges.
Split the rooftop player along the avatar factories, local input rig, and
body mounting lifecycle. Keep the desktop and XR update paths intact, and
verify that avatar swaps continue to preserve the tracked head and hands.

## Pieces

| Piece | Where |
|---|---|
| `App.launch(path)`, `App.home()`, `App.last_error()` | `src/scripting/app_api.rs`, request slot in `src/engine/app_launch.rs`. Hosts that don't enable it (desktop) report the API as unavailable. |
| `FileBrowser.selection(b).path`, `FileBrowser.entry_at(b, hit)` | Root-relative path of the selected file, or the name and path of the local MMS file under a pointer. The lookup is available on all hosts that use the engine's MMS runtime. |
| `App.launcher_pins()`, `App.save_launcher_pins(json)` | Shared MMS bindings. The Android launcher configures the file path. A host without a configured path reads an empty list and skips the write. |
| Launcher scene | `android/examples/launcher.mms`: file browser, Pinned Files, Launch/Refresh, the selected path, status, and the settings dock. |
| Project root and Home | `android/src/launcher.rs`: project folder, bundled fallback, menu-hold Home. |
| Scene switching | `android/src/scene_runtime.rs` (`switch_scene`): new `Universe` and a new renderer per launch. |
| Sync | `android/packaging/sync-project.sh [--launch]`. |
| Dock material | `dock({ material })` passes a custom material to its panel; Android needs one on every surface. |

## Behavior

- **Project root**: `/sdcard/Android/data/org.mittens.engine.dev/files/project/`
  (the activity's external files folder), with the repository's layout. It is
  the process working directory and the engine asset root, so `assets/...`
  URIs and relative imports resolve as on desktop.
- **Bundled fallback**: the launcher and its imports ship in the APK and are
  written into the project root only where a file is missing. Pushed files
  win. Without a pushed project, the browser shows `android/examples/`.
- **Launch**: `App.launch` is taken at the next frame boundary. The host loads
  the file into a new `Universe` and rebuilds the renderer, which frees the
  previous scene's meshes, textures and pipelines.
- **Failure**: a scene that fails to load, or that the renderer rejects
  (legacy materials, bloom, mirrors, skinning until that lands, ...), returns
  home. The launcher shows the reason from `App.last_error()`. A launcher that
  fails to load is fatal, as before.
- **Home**: hold the left menu button for 0.6 s. The right menu button is the
  runtime's system button.
- **Fixed at startup**: the swapchain resolution and display refresh rate come
  from the launcher scene's `RendererSettings`. Launched scenes cannot change
  them.

## Smoke test (Focus 3)

```sh
export ANDROID_HOME="$HOME/Android/Sdk"
CARGO_PROFILE_DEV_OPT_LEVEL=3 android/packaging/build-apk.sh --features launcher
adb install --no-incremental -r target/debug/apk/mitten-droid.apk
android/packaging/sync-project.sh --launch
adb logcat -v threadtime 'mitten-droid:I' '*:S' | grep -E 'launcher|LAUNCH|FAILED|stdio'
```

- [ ] Launcher appears; the log shows `launcher project_root=...`.
- [ ] Browser lists `examples/`; Up stops at the project root; right stick scrolls.
- [ ] Selecting an MMS file shows its path above FILES; Launch (gold, top row) opens it.
      Try `android/examples/sakura-stage-lean.mms` first (known to render).
- [ ] Pinned Files fills each row before wrapping. A starter card opens its
      Android scene. Add a pin, remove a starter pin, and reopen Home to check both.
- [ ] Holding the left menu button returns home; the log shows `LAUNCH scene=android/examples/launcher.mms`.
- [ ] Launching a desktop-only example (for example one with bloom) returns
      home with the rejection reason shown.
- [ ] Repeated launch/home cycles don't grow memory (`adb shell dumpsys meminfo org.mittens.engine.dev`).
- [ ] Dock: Theme switches Light/Dark and restores the choice after reopening
      Home. Graphics opens and closes its panel; foveation can be changed.
- [ ] Without a pushed project (`adb shell rm -r .../files/project`), the
      launcher still starts and shows the push hint.

- [ ] Tracking space: logcat shows `reference_spaces=[...] using=STAGE floor_offset_m=0`.
  The list may now include `LOCAL_FLOOR` where the runtime supports
  `XR_EXT_local_floor`. Without STAGE the host uses `LOCAL_FLOOR`, else
  `LOCAL` lowered by `floor_offset_m=1.6`, so y = 0 stays near the floor.
  Floors sit at your real floor and the launcher window near eye height.
- [ ] Humanoid panel (dock, in the launcher and the first-person scene): the
  floor correction slider moves the view; after release it is saved to
  `project/.config/mittens/xr-calibration.json` and applies in the next scene.
  Desired height changes Mitten's size live in the first-person scene.
- [ ] First-person Mitten: launch `android/examples/mitten-first-person.mms`.
  Looking down shows the skinned body; controllers drive the arms (arm IK) and
  the left stick walks (walking IK). Eye/lash layers use alpha discard in
  `anime-cutout.frag` (opaque base), so they draw in the same tiled pass. A
  renderer rejection returns home with the reason in the status line.
- [ ] Native eyes (Focus 3 with the eye tracker module): logcat shows
  `native eyes: XR_HTC_eye_tracker advertised=true enabled=true ...
  supportsEyeTracking=true`, then `XR_HTC_eye_tracker created`, then
  `openness valid=true` once worn. Blinking each eye closes Mitten's matching
  eyelid. Without the module: `supportsEyeTracking=false`, and the scene runs
  normally.
  About once a second the log prints raw `L valid= open= R valid= open=`.
  Note whether `valid` stays true during a blink and a wink, and what open
  reads with relaxed eyes (ALVR saw about 0.91-0.93). Attach the module and
  calibrate (Settings > Inputs > Eye tracker > Calibrate) before launching.

## Next

- Load and switch the Home avatar while retaining the launcher controller
  targets for the file browser and pinboard.
- A per-file compatibility hint, so desktop-only scenes are marked before launch.
- Optional: make the launcher the default APK scene.

## Launcher test organization

Move launcher pin and theme tests out of `src/scripting/file_browser/tests.rs`
into a launcher-specific test module. Reuse the interaction fixtures and the
headless engine path without adding scene updates or runtime work. Run both
suites after the move and verify that pinning, reopening the launcher, and
launching a pinned file still pass.
