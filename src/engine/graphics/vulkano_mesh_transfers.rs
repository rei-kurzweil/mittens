// Mesh data on its way to the GPU: copies gathered between frames and run
// ahead of the next one, on the same queue, so nothing waits for them. Every
// Vulkano primary command buffer puts a barrier before its first use of a
// buffer, which orders a copy after the frames that read its destination and
// before those recorded later.

/// Staging memory held for copies not yet submitted (loading a scene gathers
/// all its meshes before its first frame).
const MESH_TRANSFER_LIMIT: DeviceSize = 64 << 20;

#[derive(Default)]
struct MeshTransfers {
    copies: Vec<CopyBufferInfo>,
    bytes: DeviceSize,
}

impl VulkanoState {
    fn queue_mesh_copies(
        &mut self,
        copies: Vec<CopyBufferInfo>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        for copy in copies {
            self.mesh_transfers.bytes += copy.src_buffer.size();
            self.mesh_transfers.copies.push(copy);
        }
        if self.mesh_transfers.bytes > MESH_TRANSFER_LIMIT {
            self.submit_mesh_transfers(true)?;
        }
        Ok(())
    }

    /// Run the gathered copies after everything submitted so far. Called
    /// before a view is recorded.
    fn submit_mesh_transfers(&mut self, wait: bool) -> Result<(), Box<dyn std::error::Error>> {
        if self.mesh_transfers.copies.is_empty() {
            return Ok(());
        }
        let queue = self.context.graphics_queue().clone();
        let mut cbb = AutoCommandBufferBuilder::primary(
            self.command_buffer_allocator.clone(),
            queue.queue_family_index(),
            CommandBufferUsage::OneTimeSubmit,
        )?;
        for copy in std::mem::take(&mut self.mesh_transfers).copies {
            cbb.copy_buffer(copy)?;
        }
        let device = self.context.device().clone();
        let prior = self
            .submission_future
            .take()
            .unwrap_or_else(|| sync::now(device).boxed());
        let mut future = chain_primary(prior, queue, cbb.build()?)?.then_signal_fence_and_flush()?;
        if wait {
            future.wait(None)?;
            future.cleanup_finished();
        }
        self.perf_queue_submissions += 1;
        self.submission_future = Some(future.boxed());
        Ok(())
    }

    fn staged_indices(
        &self,
        indices: &[u32],
    ) -> Result<Subbuffer<[u32]>, Box<dyn std::error::Error>> {
        Ok(Buffer::from_iter(
            self.context.memory_allocator().clone(),
            BufferCreateInfo {
                usage: BufferUsage::TRANSFER_SRC,
                ..Default::default()
            },
            AllocationCreateInfo {
                memory_type_filter: MemoryTypeFilter::PREFER_HOST
                    | MemoryTypeFilter::HOST_SEQUENTIAL_WRITE,
                ..Default::default()
            },
            indices.iter().copied(),
        )?)
    }

    /// A mesh with `base`'s vertex buffer, the same one, and its own indices.
    pub fn upload_mesh_indices(
        &mut self,
        handle: MeshHandle,
        base: MeshHandle,
        indices: &[u32],
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mesh = self.meshes.get(&base).ok_or("no such mesh")?;
        if mesh.deformation_base.is_some() {
            return Err("a skinned mesh's vertices are not shared".into());
        }
        let (vertices, vertex_count) = (mesh.vertices.clone(), mesh.vertex_count);
        if indices.is_empty() || indices.iter().any(|&index| index >= vertex_count) {
            return Err("indices do not fit the mesh".into());
        }
        let source = self.staged_indices(indices)?;
        let target = Buffer::new_slice::<u32>(
            self.context.memory_allocator().clone(),
            BufferCreateInfo {
                usage: BufferUsage::INDEX_BUFFER | BufferUsage::TRANSFER_DST,
                ..Default::default()
            },
            AllocationCreateInfo {
                memory_type_filter: MemoryTypeFilter::PREFER_DEVICE,
                ..Default::default()
            },
            indices.len() as DeviceSize,
        )?;
        self.queue_mesh_copies(vec![CopyBufferInfo::buffers(source, target.clone())])?;
        self.meshes.insert(
            handle,
            VulkanoGpuMesh {
                vertices,
                deformation_base: None,
                deformation_skin_base: None,
                morph_delta_base: None,
                vertex_count,
                indices: target,
                index_count: indices.len() as u32,
            },
        );
        Ok(())
    }

    /// Overwrite some of a mesh's indices, from `first` on, in its own buffer:
    /// command buffers recorded with it stay valid.
    pub fn write_mesh_indices(
        &mut self,
        handle: MeshHandle,
        first: usize,
        indices: &[u32],
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mesh = self.meshes.get(&handle).ok_or("no such mesh")?;
        let end = first + indices.len();
        if indices.is_empty()
            || end > mesh.index_count as usize
            || indices.iter().any(|&index| index >= mesh.vertex_count)
        {
            return Err("indices do not fit the mesh".into());
        }
        let target = mesh
            .indices
            .clone()
            .slice(first as DeviceSize..end as DeviceSize);
        let source = self.staged_indices(indices)?;
        self.queue_mesh_copies(vec![CopyBufferInfo::buffers(source, target)])
    }
}
