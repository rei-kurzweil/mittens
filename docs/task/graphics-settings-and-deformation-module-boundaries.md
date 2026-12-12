# Graphics settings and deformation module boundaries

Proposed follow-up for the graphics settings host and panel, and the Android
deformation renderer. Implement when approved.

- Group the desktop-oriented controls in the shared graphics settings panel
  separately from the XR, skinning and glow controls used by the mobile panel. Keep
  state readback and the panel's change subscription shared. Group host API
  registration and dispatch by graphics feature so their signatures and
  validation stay together.
- In Android's deformation renderer, separate retained mesh inputs and their
  upload from frame job preparation and compute recording. Keep pipeline and
  descriptor lifetimes with the renderer and preserve one batched dispatch path
  and one output cache across both eyes. Preserve the packed and unpacked
  layouts and avoid additional allocations or copies in frame recording.
- Keep Android frame recording and resource upload in separate `SceneRenderer`
  implementation files as those paths grow. Both should retain direct access
  to the renderer state with no added dispatch or attachment lifetime changes.
- Keep display refresh negotiation and app submission timing with the XR
  session boundary. The scene runtime should only resolve the active scene's
  request and publish runtime feedback. Verify that idle frames issue no refresh
  requests and that refresh changes reuse the same swapchain.
- Keep XR resolution capability snapshots with swapchain setup and pass them
  to MMS scene creation. Validate asymmetric view sizes, mismatched view and
  system limits, and scene changes on the same Android swapchain. Keep native
  runtime queries out of steady-state frames.
- Keep the renderer smoke executable's entry point focused on fixture selection.
  Separate controller-driven scene fixtures from Vulkan bootstrap so they can
  share one device and avoid repeated pipeline creation within a run.
- Move desktop deformation mesh input preparation and upload out of
  `vulkano_renderer.rs` into the existing deformation implementation. Preserve
  the shared input arenas, buffer generations and batched copies.

Validate panel synchronization and minimize/restore with the MMS tests. Run the
Android skinned renderer smoke and desktop deformation readback, then compare
frame preparation, recording and GPU timings on the same first-person Mitten
workload with both influence limits and both Android skin input formats.
