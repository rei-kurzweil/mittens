//! The runtime recommendation, reported limits, and allocated stereo image size.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct XrResolutionInfo {
    pub recommended: [u32; 2],
    pub view_maximum: [u32; 2],
    pub swapchain_maximum: [u32; 2],
    pub active: Option<[u32; 2]>,
}

impl XrResolutionInfo {
    pub fn from_views(
        views: &[openxr::ViewConfigurationView],
        system: openxr::SystemGraphicsProperties,
    ) -> Option<Self> {
        let first = views.first()?;
        let mut info = Self {
            recommended: [first.recommended_image_rect_width, first.recommended_image_rect_height],
            view_maximum: [first.max_image_rect_width, first.max_image_rect_height],
            swapchain_maximum: [system.max_swapchain_image_width, system.max_swapchain_image_height],
            active: None,
        };
        // One extent is shared by the stereo array layers.
        for view in &views[1..] {
            info.recommended[0] = info.recommended[0].max(view.recommended_image_rect_width);
            info.recommended[1] = info.recommended[1].max(view.recommended_image_rect_height);
            info.view_maximum[0] = info.view_maximum[0].min(view.max_image_rect_width);
            info.view_maximum[1] = info.view_maximum[1].min(view.max_image_rect_height);
        }
        (!info.recommended.contains(&0) && !info.maximum().contains(&0)).then_some(info)
    }

    pub fn maximum(self) -> [u32; 2] {
        std::array::from_fn(|axis| self.view_maximum[axis].min(self.swapchain_maximum[axis]))
    }

    pub fn select(self, requested: Option<[u32; 2]>) -> Result<[u32; 2], String> {
        let size = requested.unwrap_or(self.recommended);
        let maximum = self.maximum();
        if size.contains(&0) || maximum.contains(&0) {
            return Err("OpenXR eye resolution and maximum must be nonzero".into());
        }
        Ok(std::array::from_fn(|axis| size[axis].min(maximum[axis])))
    }

    /// Scale both axes together and stop at the first reported limit.
    pub fn suggestions(self) -> Vec<[u32; 2]> {
        let maximum = self.maximum();
        if maximum.contains(&0) || self.recommended.contains(&0) {
            return Vec::new();
        }
        let limit = (f64::from(maximum[0]) / f64::from(self.recommended[0]))
            .min(f64::from(maximum[1]) / f64::from(self.recommended[1]));
        let mut sizes: Vec<_> = [0.5_f64, 0.75, 0.875, 1.0, 1.25, 1.5, limit]
            .into_iter()
            .map(|scale| {
                std::array::from_fn(|axis| {
                    ((f64::from(self.recommended[axis]) * scale.min(limit)).round() as u32)
                        .clamp(1, maximum[axis])
                })
            })
            .collect();
        sizes.dedup();
        sizes
    }
}

#[cfg(test)]
mod tests {
    use super::XrResolutionInfo;
    #[test]
    fn uses_runtime_recommendation_or_clamps_requested_size() {
        let focus = XrResolutionInfo {
            recommended: [1712, 1712],
            view_maximum: [3440, 3440],
            swapchain_maximum: [1712, 1712],
            active: None,
        };
        assert_eq!(focus.select(None).unwrap(), [1712, 1712]);
        assert_eq!(focus.select(Some([4000, 800])).unwrap(), [1712, 800]);
        assert!(focus.select(Some([0, 10])).is_err());
        assert_eq!(focus.suggestions(), [[856, 856], [1284, 1284], [1498, 1498], [1712, 1712]]);

        let asymmetric = XrResolutionInfo {
            recommended: [1600, 2000],
            view_maximum: [2700, 2600],
            swapchain_maximum: [2400, 3000],
            active: None,
        };
        assert_eq!(asymmetric.maximum(), [2400, 2600]);
        assert_eq!(asymmetric.suggestions().last(), Some(&[2080, 2600]));
    }

    #[test]
    fn combines_asymmetric_view_limits_for_stereo_array_layers() {
        let left = openxr::ViewConfigurationView {
            recommended_image_rect_width: 1600,
            recommended_image_rect_height: 2000,
            max_image_rect_width: 2700,
            max_image_rect_height: 2900,
            recommended_swapchain_sample_count: 1,
            max_swapchain_sample_count: 1,
        };
        let right = openxr::ViewConfigurationView {
            recommended_image_rect_width: 1660,
            recommended_image_rect_height: 1900,
            max_image_rect_width: 3000,
            max_image_rect_height: 2600,
            ..left
        };
        let system = openxr::SystemGraphicsProperties {
            max_swapchain_image_width: 2400,
            max_swapchain_image_height: 3000,
            max_layer_count: 16,
        };
        let info = XrResolutionInfo::from_views(&[left, right], system).unwrap();
        assert_eq!(info.recommended, [1660, 2000]);
        assert_eq!(info.view_maximum, [2700, 2600]);
        assert_eq!(info.maximum(), [2400, 2600]);
        assert_eq!(info.active, None);
        assert!(XrResolutionInfo::from_views(&[], system).is_none());
    }
}
