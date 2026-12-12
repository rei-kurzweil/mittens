//! Feature selection at the frame boundary, outside all draw loops.
use crate::{
    graphics_device::Gpu,
    xr_host::{Report, Result},
};
use ash::vk;
use mittens_engine::engine::ecs::system::graphics_settings_system::XrRefreshRateFeedback;
use mittens_engine::engine::graphics::xr_resolution::XrResolutionInfo;
use std::{path::Path, sync::Arc};

pub(crate) enum FrameRenderer {
    #[cfg(not(feature = "mobile-renderer"))]
    Triangle(crate::triangle_probe::Renderer),
    #[cfg(feature = "mobile-renderer")]
    Scene(crate::scene_runtime::SceneRuntime),
}
pub(crate) struct FrameSetup {
    #[cfg(feature = "mobile-renderer")]
    scene: crate::scene_runtime::PreparedScene,
}
impl FrameSetup {
    pub fn new(directory: Option<&Path>, resolution: XrResolutionInfo) -> Result<Self> {
        #[cfg(feature = "mobile-renderer")]
        {
            let scene = if cfg!(feature = "launcher") {
                crate::demo_assets::DemoScene::Launcher
            } else if cfg!(feature = "shell-demo") {
                crate::demo_assets::DemoScene::Shell
            } else if cfg!(feature = "cube-demo") {
                crate::demo_assets::DemoScene::Cubes
            } else if cfg!(feature = "profile-ui") {
                crate::demo_assets::DemoScene::SakuraStage
            } else if cfg!(feature = "profile-collision") {
                crate::demo_assets::DemoScene::SakuraCollision
            } else if cfg!(feature = "noise-bench") {
                crate::demo_assets::DemoScene::NoiseBench
            } else {
                crate::demo_assets::DemoScene::SakuraLean
            };
            Ok(Self {
                scene: crate::scene_runtime::PreparedScene::load(
                    directory.ok_or("Android files directory is required for the mobile scene")?,
                    scene,
                    Some(resolution),
                )?,
            })
        }
        #[cfg(not(feature = "mobile-renderer"))]
        {
            let _ = (directory, resolution);
            Ok(Self {})
        }
    }
    pub fn desired_xr_resolution(&self) -> Option<[u32; 2]> {
        #[cfg(feature = "mobile-renderer")]
        {
            self.scene.desired_xr_resolution()
        }
        #[cfg(not(feature = "mobile-renderer"))]
        {
            Some([1024, 1024])
        }
    }
}
impl FrameRenderer {
    pub fn scene_generation(&self) -> u64 {
        match self {
            #[cfg(feature = "mobile-renderer")]
            Self::Scene(scene) => scene.scene_generation(),
            #[cfg(not(feature = "mobile-renderer"))]
            Self::Triangle(_) => 0,
        }
    }

    pub fn preferred_xr_refresh_rate(&self) -> Option<f32> {
        match self {
            #[cfg(feature = "mobile-renderer")]
            Self::Scene(scene) => scene.preferred_xr_refresh_rate(),
            #[cfg(not(feature = "mobile-renderer"))]
            Self::Triangle(_) => None,
        }
    }

    pub fn set_refresh_rate_feedback(&mut self, _feedback: &XrRefreshRateFeedback) {
        #[cfg(feature = "mobile-renderer")]
        match self {
            Self::Scene(scene) => scene.set_refresh_rate_feedback(_feedback),
        }
    }

    #[cfg(feature = "mobile-renderer")]
    pub fn set_external_frame(
        &mut self,
        frame: mittens_engine::engine::ecs::system::external_xr_frame::ExternalXrFrame,
    ) {
        match self {
            Self::Scene(scene) => scene.set_external_frame(frame),
        }
    }
    #[cfg(feature = "mobile-renderer")]
    pub fn set_menu_down(&mut self, down: bool) {
        match self {
            Self::Scene(scene) => scene.set_menu_down(down),
        }
    }
    pub fn new(
        gpu: Arc<Gpu>,
        format: vk::Format,
        extent: vk::Extent2D,
        images: Vec<u64>,
        setup: FrameSetup,
        report: &mut Report,
    ) -> Result<Self> {
        #[cfg(feature = "mobile-renderer")]
        {
            Ok(Self::Scene(crate::scene_runtime::SceneRuntime::new(
                gpu,
                format,
                extent,
                images,
                setup.scene,
                report,
            )?))
        }
        #[cfg(not(feature = "mobile-renderer"))]
        {
            let _ = (setup, report);
            Ok(Self::Triangle(crate::triangle_probe::Renderer::new(
                gpu, format, extent, images,
            )?))
        }
    }
    pub fn draw(
        &mut self,
        index: usize,
        views: &[openxr::View],
        time: openxr::Time,
        triangle: bool,
        report: &mut Report,
    ) -> Result<&'static str> {
        match self {
            #[cfg(feature = "mobile-renderer")]
            Self::Scene(scene) => {
                let _ = triangle;
                scene.draw(index, views, time, report)
            }
            #[cfg(not(feature = "mobile-renderer"))]
            Self::Triangle(renderer) => {
                let _ = (views, time, report);
                renderer.draw(index, triangle)?;
                Ok(if triangle {
                    "stereo_triangle"
                } else {
                    "stereo_clear"
                })
            }
        }
    }
}
