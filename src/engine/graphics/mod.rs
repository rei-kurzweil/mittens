pub mod ao_bake;
pub mod bounds;
pub(crate) mod box_shell;
pub mod composed_mesh;
pub mod csg_mesh;
pub mod custom_material;
pub mod deformation;
pub mod draw_census;
pub(crate) mod glyph_runs;
#[cfg(test)]
pub(crate) mod deformation_reference;
pub(crate) mod implicit_mesh;
pub mod light_data;
mod material_cache;
mod material_binding_key;
pub mod materials;
pub mod mesh;
pub mod mipmaps;
pub mod part_table;
pub mod pipeline_descriptor_set_layouts;
pub mod planar_transparency_optimizer;
pub mod post_processing;
pub mod primitives;
pub mod render_assets;
pub mod render_info;
pub(crate) mod renderer_context;
pub mod shader_includes;
pub mod skin;
pub(crate) mod surface_samplers;
mod visual_mirror;
pub mod visual_world;
pub mod vulkano_renderer;
#[cfg(feature = "desktop")]
pub(crate) mod vulkano_swapchain;
pub mod xr_renderer;
pub mod xr_resolution;
pub mod xr_swapchain;

pub use mesh::{CpuMesh, CpuVertex, MeshFactory};
pub use post_processing::{
    BloomConfig, BloomSource, BlurPassConfig, BokehConfig, EmissivePassConfig,
    PostProcessingConfig, PostProcessingRenderer,
};
#[allow(unused_imports)]
pub use primitives::{
    GpuRenderable, Material, MaterialHandle, MeshHandle, Renderable, TextureHandle, Transform,
    TransformMatrix,
};

pub use render_assets::{BuiltinMeshType, RenderAssets};
pub use skin::{Skin, SkinId};
pub use visual_world::TextureFiltering;
pub use visual_world::VisualWorld;
pub use visual_world::{CameraData, CameraTarget, VisualCamera};
pub(crate) mod vulkano_texture_upload;
pub use vulkano_renderer::VulkanoRenderer;
pub use xr_swapchain::XRSwapchain;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MsaaMode {
    Off,
    Msaa2x,
    Msaa4x,
}

impl Default for MsaaMode {
    fn default() -> Self {
        Self::Msaa4x
    }
}

/// Minimal Vulkan handle bundle for OpenXR session creation.
///
/// OpenXR wants raw Vulkan handles as opaque pointers.
#[derive(Debug, Clone, Copy)]
pub struct XrVulkanGraphics {
    pub vk_instance: openxr::sys::platform::VkInstance,
    pub vk_physical_device: openxr::sys::platform::VkPhysicalDevice,
    pub vk_device: openxr::sys::platform::VkDevice,
    pub vk_queue: *const std::ffi::c_void,
    pub queue_family_index: u32,
    pub queue_index: u32,
}

pub use render_info::RenderInfo;
/// Trait for uploading CPU meshes to GPU.
/// This abstraction allows different renderer implementations
/// to provide mesh uploading functionality without exposing renderer-specific details.
pub trait MeshUploader {
    /// Release exclusively owned runtime geometry after removing its instances.
    fn release_mesh(&mut self, _handle: MeshHandle) {}
    fn upload_mesh(&mut self, mesh: &CpuMesh) -> Result<MeshHandle, Box<dyn std::error::Error>>;
    /// A mesh that shares `base`'s vertices and has its own indices. An error
    /// means the caller has to upload the whole mesh.
    fn upload_mesh_indices(
        &mut self,
        _base: MeshHandle,
        _indices: &[u32],
    ) -> Result<MeshHandle, Box<dyn std::error::Error>> {
        Err("sharing vertices is not supported by this renderer".into())
    }
    /// Overwrite some of a mesh's indices, from `first` on. An error means
    /// nothing was written.
    fn write_mesh_indices(
        &mut self,
        _mesh: MeshHandle,
        _first: usize,
        _indices: &[u32],
    ) -> Result<(), Box<dyn std::error::Error>> {
        Err("updating a mesh is not supported by this renderer".into())
    }
}

/// Trait for uploading decoded textures to the GPU.
///
/// Textures are provided as RGBA8 pixels.
pub trait TextureUploader {
    fn upload_texture_rgba8(
        &mut self,
        rgba: &[u8],
        width: u32,
        height: u32,
    ) -> Result<TextureHandle, Box<dyn std::error::Error>>;

    fn upload_texture_bc7(
        &mut self,
        bc7_blocks: &[u8],
        width: u32,
        height: u32,
        srgb: bool,
    ) -> Result<TextureHandle, Box<dyn std::error::Error>>;

    /// One level of 2D ASTC LDR blocks (16 bytes each), linear UNorm.
    /// Renderers without ASTC support report an error rather than decoding.
    fn upload_texture_astc(
        &mut self,
        _blocks: &[u8],
        _width: u32,
        _height: u32,
        _block: [u32; 2],
    ) -> Result<TextureHandle, Box<dyn std::error::Error>> {
        Err("ASTC textures are not supported by this renderer".into())
    }
}

/// Convenience super-trait for types that can upload both meshes and textures.
pub trait RenderUploader: MeshUploader + TextureUploader {}

impl<T> RenderUploader for T where T: MeshUploader + TextureUploader {}

/// Graphics/Vulkan placeholder.
pub struct Graphics;

impl Graphics {
    pub fn new() -> Self {
        Self
    }
}

/// Shared scene depth/stencil format, independent of window presentation.
pub(crate) const DEPTH_STENCIL_FORMAT: vulkano::format::Format =
    vulkano::format::Format::D32_SFLOAT_S8_UINT;
