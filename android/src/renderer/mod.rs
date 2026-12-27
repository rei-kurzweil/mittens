//! Application-owned, classic-pass opaque surface renderer for mobile Vulkan.
//! The engine supplies retained materials, transforms and the ordered draw stream.
mod deformation;
mod foveation;
mod gpu_timing;
mod materials;
mod pass;
mod pipeline;
mod resources;
pub(crate) mod view;

use crate::{
    graphics_device::Gpu,
    xr_host::{ApiResult, Result},
};
use ash::vk;
use materials::Materials;
use mittens_engine::engine::graphics::{
    CpuMesh, MeshHandle, MeshUploader, TextureHandle, TextureUploader,
    visual_world::{DrawBatch, RenderOp, VisualWorld},
};
use pass::EyePass;
use resources::{Buffer, Image, bytes};
use std::sync::Arc;
use view::{CameraUniform, EyeCamera};

struct Mesh {
    /// Shared by meshes that differ only in their indices.
    vertices: Arc<Buffer>,
    indices: Buffer,
    count: u32,
}
#[repr(C)]
struct Draw {
    model: [[f32; 4]; 4],
    color: [f32; 4],
    /// First output vertex of a deformed instance (instance location 7).
    deformed_base: u32,
    _pad: [u32; 3],
}

#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct Stats {
    pub draws: usize,
    pub instances: usize,
    pub pipelines: usize,
    pub bindings: usize,
    pub meshes: usize,
    pub textures: usize,
    pub instance_capacity: usize,
    pub lights: usize,
    pub cpu_prepare_ms: f64,
    pub cpu_record_ms: f64,
    pub gpu_wait_ms: f64,
    pub gpu_ms: Option<f64>,
    pub deformation_jobs: usize,
    /// 16 or 32: the skin input precision this run uses.
    pub skin_bits: u32,
    pub skinning_influences: u32,
}
pub(crate) struct SceneRenderer {
    gpu: Arc<Gpu>,
    pool: vk::CommandPool,
    command: vk::CommandBuffer,
    fence: vk::Fence,
    materials: Materials,
    pass: EyePass,
    foveation: foveation::FixedFoveation,
    meshes: Vec<Option<Mesh>>,
    textures: Vec<Image>,
    instance_buffer: Buffer,
    instances: Vec<Draw>,
    /// Per packed instance: whether its deformation output is valid.
    deformed: Vec<bool>,
    deformation: deformation::Deformation,
    gpu_timing: Option<gpu_timing::GpuTiming>,
}
impl Drop for SceneRenderer {
    fn drop(&mut self) {
        unsafe {
            // Also covers queue submission/fence failures before the normal wait.
            let _ = self.gpu.device.device_wait_idle();
            self.gpu.device.destroy_fence(self.fence, None);
            self.gpu.device.destroy_command_pool(self.pool, None);
        }
    }
}
impl SceneRenderer {
    #[allow(dead_code)] // 1x entry point for the matched desktop comparison.
    pub fn new(
        gpu: Arc<Gpu>,
        format: vk::Format,
        extent: vk::Extent2D,
        images: Vec<u64>,
    ) -> Result<Self> {
        Self::with_samples(gpu, format, extent, images, vk::SampleCountFlags::TYPE_1)
    }
    pub fn with_samples(
        gpu: Arc<Gpu>,
        format: vk::Format,
        extent: vk::Extent2D,
        images: Vec<u64>,
        samples: vk::SampleCountFlags,
    ) -> Result<Self> {
        let pass = EyePass::new(gpu.clone(), format, extent, &images, samples)?;
        let foveation =
            foveation::FixedFoveation::new(gpu.clone(), format, extent, images, samples);
        let materials = Materials::new(gpu.clone())?;
        let deformation = deformation::Deformation::new(gpu.clone())?;
        materials.bind_deformed(&deformation.output);
        let instance_buffer = Buffer::new(
            gpu.clone(),
            64 * std::mem::size_of::<Draw>(),
            vk::BufferUsageFlags::VERTEX_BUFFER,
        )?;
        let gpu_timing = gpu_timing::GpuTiming::new(gpu.clone())?;
        let mut renderer = Self {
            gpu,
            pass,
            foveation,
            materials,
            meshes: Vec::new(),
            textures: Vec::new(),
            instance_buffer,
            instances: Vec::with_capacity(64),
            deformed: Vec::with_capacity(64),
            deformation,
            gpu_timing,
            pool: vk::CommandPool::null(),
            command: vk::CommandBuffer::null(),
            fence: vk::Fence::null(),
        };
        // Texture 0 is the explicit white binding for an untextured surface.
        renderer.textures.push(resources::upload_rgba(
            renderer.gpu.clone(),
            &[255; 4],
            1,
            1,
            true,
        )?);
        unsafe {
            renderer.pool = renderer
                .gpu
                .device
                .create_command_pool(
                    &vk::CommandPoolCreateInfo::default()
                        .queue_family_index(renderer.gpu.family)
                        .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER),
                    None,
                )
                .api("scene command pool")?;
            renderer.command = renderer
                .gpu
                .device
                .allocate_command_buffers(
                    &vk::CommandBufferAllocateInfo::default()
                        .command_pool(renderer.pool)
                        .level(vk::CommandBufferLevel::PRIMARY)
                        .command_buffer_count(1),
                )
                .api("scene command buffer")?[0];
            renderer.fence = renderer
                .gpu
                .device
                .create_fence(&vk::FenceCreateInfo::default(), None)
                .api("scene fence")?;
        }
        Ok(renderer)
    }
    pub fn set_foveation(
        &mut self,
        quality: mittens_engine::engine::ecs::system::graphics_settings_system::XrFoveationQuality,
        cameras: &[EyeCamera; 2],
    ) -> Option<(
        mittens_engine::engine::ecs::system::graphics_settings_system::XrFoveationFeedback,
        Option<String>,
    )> {
        self.foveation.update(quality, cameras)
    }
    pub fn attachment_policy(&self) -> String {
        let color = if self.pass.samples == vk::SampleCountFlags::TYPE_1 {
            "color=CLEAR/STORE"
        } else {
            "msaa_color=CLEAR/DONT_CARE resolve=DONT_CARE/STORE"
        };
        format!(
            "classic opaque eye pass; {color} depth=CLEAR/DONT_CARE transient=true depth_lazy={} format={:?} samples={} msaa_lazy={} in_pass_resolve={}",
            self.pass.lazy_depth(),
            self.pass.depth_format,
            self.pass.samples.as_raw(),
            self.pass.lazy_msaa_color(),
            self.pass.samples != vk::SampleCountFlags::TYPE_1,
        )
    }
    pub fn draw(
        &mut self,
        index: usize,
        visuals: &mut VisualWorld,
        cameras: &[EyeCamera; 2],
    ) -> Result<Stats> {
        let pass = self.foveation.pass().unwrap_or(&self.pass);
        let foveated = self.foveation.pass().is_some();
        let prepare_start = std::time::Instant::now();
        if index >= pass.target_count() {
            return Err("eye target index out of range".into());
        }
        if visuals.effective_post_processing().is_active() || !visuals.mirrors().is_empty() {
            return Err(
                "post-processing and mirrors are unsupported by the mobile opaque pass".into(),
            );
        }
        // Reject unsupported scene semantics instead of rendering them incorrectly
        // or selecting a legacy program. Every retained instance is checked,
        // including ones placed in phases other than the opaque stream.
        for instance in visuals.instances() {
            if instance.transparent_cutout
                || instance.overlay
                || instance.background_occluded_lit
                || instance.emissive != 0.0
                || (instance.multiple_layers
                    && (instance.opacity < 0.999 || instance.color[3] < 0.999))
                || instance.toon_outline.is_some()
                || instance.stencil_ref != 0
                || instance.is_stencil_clip
            {
                return Err(format!(
                    "unsupported mobile surface: opacity={} alpha={} cutout={} background={} overlay={} occluded_lit={} emissive={} transmission={} outline={} stencil={} clip={}",
                    instance.opacity,
                    instance.color[3],
                    instance.transparent_cutout,
                    instance.background,
                    instance.overlay,
                    instance.background_occluded_lit,
                    instance.emissive,
                    instance.transmission[2],
                    instance.toon_outline.is_some(),
                    instance.stencil_ref,
                    instance.is_stencil_clip
                ));
            }
            if instance.material_instance.is_none() {
                return Err(
                    "mobile renderer requires a custom Material(definition) on every surface"
                        .into(),
                );
            }
        }
        // Jobs for dirty skinned instances; recorded before both eye passes.
        if self.deformation.prepare(visuals)? {
            self.materials.bind_deformed(&self.deformation.output);
        }
        let visuals = &*visuals;
        self.materials.collect(&visuals.materials)?;
        self.materials.update_lights(visuals.drawn_lights())?;
        let (ops, indices) = visuals.opaque_stream();
        let (transparent_ops, transparent_indices) = visuals.transparent_single_stream();
        if ops
            .iter()
            .chain(transparent_ops)
            .any(|op| !matches!(op, RenderOp::DrawBatch(_)))
        {
            return Err("stencil clips are unsupported by the mobile opaque pass".into());
        }
        self.instances.clear();
        self.deformed.clear();
        for &index in visuals
            .background_order()
            .iter()
            .chain(indices)
            .chain(transparent_indices)
        {
            let instance = &visuals.instances()[index as usize];
            let mut color = instance.color;
            color[3] *= instance.opacity;
            self.instances.push(Draw {
                model: instance.transform.matrix_world(),
                color,
                deformed_base: instance.deformed_base,
                _pad: [0; 3],
            });
            self.deformed.push(instance.deformed_count != 0);
        }
        // Upload/compile work happens before recording the pass. Resources and
        // descriptors are retained between frames, and shared by both eyes.
        for (background, transparent, batch, base) in batches(visuals) {
            if batch.stencil_ref != 0 {
                return Err("stencil clips are unsupported".into());
            }
            self.meshes
                .get(batch.mesh.0 as usize)
                .and_then(Option::as_ref)
                .ok_or("unknown mobile mesh handle")?;
            let texture = self
                .textures
                .get(batch.texture.map_or(0, |h| h.0 as usize))
                .ok_or("unknown mobile texture handle")?;
            let id = batch
                .material_instance
                .ok_or("missing custom material in draw batch")?;
            let skinned = self.skinned(batch, base);
            self.materials.prepare(
                &visuals.materials,
                (id, batch.texture, batch.texture_filtering),
                pass.handle,
                pass.samples,
                texture,
                background,
                transparent,
                foveated,
                skinned,
            )?;
        }
        for (eye, camera) in cameras.iter().enumerate() {
            for background in [false, true] {
                let uniform = CameraUniform::new(camera, visuals, pass.extent, background);
                self.materials.update_camera(eye, background, unsafe {
                    bytes(std::slice::from_ref(&uniform))
                })?;
            }
        }
        let size = std::mem::size_of_val(self.instances.as_slice());
        if size > self.instance_buffer.capacity {
            self.instance_buffer = Buffer::new(
                self.gpu.clone(),
                size.next_power_of_two(),
                vk::BufferUsageFlags::VERTEX_BUFFER,
            )?;
        }
        self.instance_buffer
            .write(unsafe { bytes(&self.instances) })?;
        let mut stats = Stats::default();
        stats.cpu_prepare_ms = prepare_start.elapsed().as_secs_f64() * 1000.0;
        let record_start = std::time::Instant::now();
        unsafe {
            let device = &self.gpu.device;
            device
                .reset_command_pool(self.pool, vk::CommandPoolResetFlags::empty())
                .api("reset scene commands")?;
            device
                .begin_command_buffer(
                    self.command,
                    &vk::CommandBufferBeginInfo::default()
                        .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
                )
                .api("begin scene commands")?;
            if let Some(timing) = &self.gpu_timing {
                timing.start(self.command);
            }
            self.deformation
                .record(self.command, visuals.skinning_influences() as u32);
            for eye in 0..2 {
                pass.begin(self.command, index, eye, visuals.clear_color());
                for (background, transparent, batch, base) in batches(visuals) {
                    let key = (
                        batch.material_instance.unwrap(),
                        batch.texture,
                        batch.texture_filtering,
                    );
                    // Asynchronous custom compilation may still be pending on
                    // the first frames. Show the clear until it is ready.
                    let Some((pipeline, set)) = self.materials.binding(
                        &visuals.materials,
                        key,
                        background,
                        transparent,
                        foveated,
                        self.skinned(batch, base),
                    ) else {
                        continue;
                    };
                    let mesh = self.meshes[batch.mesh.0 as usize]
                        .as_ref()
                        .ok_or("retired mesh")?;
                    device.cmd_bind_pipeline(
                        self.command,
                        vk::PipelineBindPoint::GRAPHICS,
                        pipeline,
                    );
                    device.cmd_bind_descriptor_sets(
                        self.command,
                        vk::PipelineBindPoint::GRAPHICS,
                        self.materials.layout,
                        0,
                        &[
                            self.materials.camera_sets[eye][usize::from(background)],
                            set,
                        ],
                        &[],
                    );
                    device.cmd_bind_vertex_buffers(
                        self.command,
                        0,
                        &[mesh.vertices.handle, self.instance_buffer.handle],
                        &[0, 0],
                    );
                    device.cmd_bind_index_buffer(
                        self.command,
                        mesh.indices.handle,
                        0,
                        vk::IndexType::UINT32,
                    );
                    device.cmd_draw_indexed(
                        self.command,
                        mesh.count,
                        batch.count as u32,
                        0,
                        0,
                        (base + batch.start) as u32,
                    );
                    stats.draws += 1;
                    stats.instances += batch.count;
                }
                device.cmd_end_render_pass(self.command);
            }
            if let Some(timing) = &self.gpu_timing {
                timing.end(self.command);
            }
            device
                .end_command_buffer(self.command)
                .api("end scene commands")?;
            device
                .reset_fences(&[self.fence])
                .api("reset scene fence")?;
            stats.cpu_record_ms = record_start.elapsed().as_secs_f64() * 1000.0;
            let wait_start = std::time::Instant::now();
            device
                .queue_submit(
                    self.gpu.queue,
                    &[vk::SubmitInfo::default().command_buffers(&[self.command])],
                    self.fence,
                )
                .api("submit scene")?;
            // Conservative bring-up synchronization. XR must not regain the
            // image until both eye passes have completed, including on errors.
            device
                .wait_for_fences(&[self.fence], true, u64::MAX)
                .api("complete scene before XR release")?;
            stats.gpu_wait_ms = wait_start.elapsed().as_secs_f64() * 1000.0;
        }
        stats.gpu_ms = self
            .gpu_timing
            .as_ref()
            .and_then(gpu_timing::GpuTiming::elapsed_ms);
        (stats.pipelines, stats.bindings) = self.materials.counts();
        stats.meshes = self.meshes.len();
        stats.textures = self.textures.len();
        stats.instance_capacity = self.instance_buffer.capacity;
        stats.lights = visuals.lights().len();
        stats.deformation_jobs = self.deformation.jobs_last_frame;
        stats.skin_bits = if self.deformation.packed_skin { 16 } else { 32 };
        stats.skinning_influences = visuals.skinning_influences() as u32;
        Ok(stats)
    }
    /// A batch of a skinned mesh draws from the deformation output once every
    /// instance has a deformation range; until then it draws its bind pose.
    fn skinned(&self, batch: &DrawBatch, base: usize) -> bool {
        let first = base + batch.start;
        self.deformation.is_skinned(batch.mesh)
            && self
                .deformed
                .get(first..first + batch.count)
                .is_some_and(|instances| instances.iter().all(|&deformed| deformed))
    }
}
impl SceneRenderer {
    fn free_mesh_slot(&self) -> usize {
        self.meshes
            .iter()
            .position(Option::is_none)
            .unwrap_or(self.meshes.len())
    }
    fn place(&mut self, index: usize, mesh: Mesh) {
        if index == self.meshes.len() {
            self.meshes.push(Some(mesh));
        } else {
            self.meshes[index] = Some(mesh);
        }
    }
}
impl MeshUploader for SceneRenderer {
    fn release_mesh(&mut self, handle: MeshHandle) {
        // render() waits for submission completion before returning. Uploads
        // and retirement only happen between those synchronous frames.
        if let Some(slot) = self.meshes.get_mut(handle.0 as usize) {
            *slot = None;
        }
        self.deformation.release(handle);
    }
    fn upload_mesh(
        &mut self,
        mesh: &CpuMesh,
    ) -> std::result::Result<MeshHandle, Box<dyn std::error::Error>> {
        if mesh.vertices.is_empty()
            || mesh.indices_u32.is_empty()
            || mesh.indices_u32.len() % 3 != 0
            || mesh
                .indices_u32
                .iter()
                .any(|&i| i as usize >= mesh.vertices.len())
        {
            return Err("invalid triangle mesh".into());
        }
        let index = self.free_mesh_slot();
        let handle = MeshHandle(u32::try_from(index)?);
        // Skinned meshes also keep their static buffers for the bind pose.
        self.deformation.upload(handle, mesh)?;
        let mut vertices = Buffer::new(
            self.gpu.clone(),
            std::mem::size_of_val(mesh.vertices.as_slice()),
            vk::BufferUsageFlags::VERTEX_BUFFER,
        )?;
        vertices.write(unsafe { bytes(&mesh.vertices) })?;
        let mut indices = Buffer::new(
            self.gpu.clone(),
            std::mem::size_of_val(mesh.indices_u32.as_slice()),
            vk::BufferUsageFlags::INDEX_BUFFER,
        )?;
        indices.write(unsafe { bytes(&mesh.indices_u32) })?;
        let mesh = Mesh {
            vertices: Arc::new(vertices),
            indices,
            count: u32::try_from(mesh.indices_u32.len())?,
        };
        self.place(index, mesh);
        Ok(handle)
    }
    fn upload_mesh_indices(
        &mut self,
        base: MeshHandle,
        indices: &[u32],
    ) -> std::result::Result<MeshHandle, Box<dyn std::error::Error>> {
        let vertices = match self.meshes.get(base.0 as usize) {
            Some(Some(mesh)) => mesh.vertices.clone(),
            _ => return Err("no such mesh".into()),
        };
        if self.deformation.is_skinned(base) || indices.is_empty() {
            return Err("cannot share this mesh's vertices".into());
        }
        let mut buffer = Buffer::new(
            self.gpu.clone(),
            std::mem::size_of_val(indices),
            vk::BufferUsageFlags::INDEX_BUFFER,
        )?;
        buffer.write(unsafe { bytes(indices) })?;
        let index = self.free_mesh_slot();
        let handle = MeshHandle(u32::try_from(index)?);
        let mesh = Mesh {
            vertices,
            indices: buffer,
            count: u32::try_from(indices.len())?,
        };
        self.place(index, mesh);
        Ok(handle)
    }
    fn write_mesh_indices(
        &mut self,
        mesh: MeshHandle,
        first: usize,
        indices: &[u32],
    ) -> std::result::Result<(), Box<dyn std::error::Error>> {
        // As for release_mesh: no frame is in flight here.
        let Some(Some(mesh)) = self.meshes.get_mut(mesh.0 as usize) else {
            return Err("no such mesh".into());
        };
        let offset = first * std::mem::size_of::<u32>();
        mesh.indices.write_at(offset, unsafe { bytes(indices) })?;
        Ok(())
    }
}
impl TextureUploader for SceneRenderer {
    fn upload_texture_rgba8(
        &mut self,
        rgba: &[u8],
        width: u32,
        height: u32,
    ) -> std::result::Result<TextureHandle, Box<dyn std::error::Error>> {
        // Match the engine uploader's linear RGBA8 contract, including packed
        // normal/material data such as pool tiles. Do not sRGB-decode data maps.
        let image = resources::upload_rgba(self.gpu.clone(), rgba, width, height, false)?;
        let handle = TextureHandle(u32::try_from(self.textures.len())?);
        self.textures.push(image);
        Ok(handle)
    }
    fn upload_texture_bc7(
        &mut self,
        _: &[u8],
        _: u32,
        _: u32,
        _: bool,
    ) -> std::result::Result<TextureHandle, Box<dyn std::error::Error>> {
        Err("BC7 is unsupported on the Focus 3; supply ASTC or RGBA8 textures for this renderer".into())
    }
    fn upload_texture_astc(
        &mut self,
        blocks: &[u8],
        width: u32,
        height: u32,
        block: [u32; 2],
    ) -> std::result::Result<TextureHandle, Box<dyn std::error::Error>> {
        let image = resources::upload_astc(self.gpu.clone(), blocks, width, height, block)?;
        let handle = TextureHandle(u32::try_from(self.textures.len())?);
        self.textures.push(image);
        Ok(handle)
    }
}

fn batches(visuals: &VisualWorld) -> impl Iterator<Item = (bool, bool, &DrawBatch, usize)> {
    let base = visuals.background_order().len();
    let transparent_base = base + visuals.opaque_stream().1.len();
    visuals
        .background_batches()
        .iter()
        .map(|batch| (true, false, batch, 0))
        .chain(
            visuals
                .opaque_stream()
                .0
                .iter()
                .filter_map(move |op| match op {
                    RenderOp::DrawBatch(batch) => Some((false, false, batch, base)),
                    _ => None,
                }),
        )
        .chain(
            visuals
                .transparent_single_stream()
                .0
                .iter()
                .filter_map(move |op| match op {
                    RenderOp::DrawBatch(batch) => Some((false, true, batch, transparent_base)),
                    _ => None,
                }),
        )
}
