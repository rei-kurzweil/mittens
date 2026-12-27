use super::*;
use crate::engine::frame_timings::PhaseLaps;
use crate::engine::update_phases::Phase;

impl VulkanoRenderer {
    fn new_mesh_handle(&mut self) -> MeshHandle {
        let handle = MeshHandle(self.next_mesh_handle);
        self.next_mesh_handle = self.next_mesh_handle.wrapping_add(1);
        handle
    }
}

impl MeshUploader for VulkanoRenderer {
    fn release_mesh(&mut self, handle: MeshHandle) {
        if let Some(renderer) = self.vulkano.as_mut() {
            // Submitted Vulkano command buffers retain their buffer Arcs.
            renderer.meshes.remove(&handle);
        }
    }
    fn upload_mesh(&mut self, mesh: &CpuMesh) -> Result<MeshHandle, Box<dyn std::error::Error>> {
        let _time = PhaseLaps::new(Phase::MeshUploads);
        self.upload_mesh(mesh)
    }
    fn upload_mesh_indices(
        &mut self,
        base: MeshHandle,
        indices: &[u32],
    ) -> Result<MeshHandle, Box<dyn std::error::Error>> {
        let _time = PhaseLaps::new(Phase::MeshUploads);
        let handle = self.new_mesh_handle();
        let renderer = self.vulkano.as_mut().ok_or("renderer not initialized")?;
        renderer.upload_mesh_indices(handle, base, indices)?;
        Ok(handle)
    }
    fn write_mesh_indices(
        &mut self,
        mesh: MeshHandle,
        first: usize,
        indices: &[u32],
    ) -> Result<(), Box<dyn std::error::Error>> {
        let _time = PhaseLaps::new(Phase::MeshUploads);
        let renderer = self.vulkano.as_mut().ok_or("renderer not initialized")?;
        renderer.write_mesh_indices(mesh, first, indices)
    }
}
