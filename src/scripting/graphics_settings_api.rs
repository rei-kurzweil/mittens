//! Built-in graphics settings table and host dispatch, shared by all MMS panels.
#[cfg(test)]
#[path = "graphics_settings_panel_tests.rs"]
mod tests;
use super::MittensHost;
use crate::engine::graphics::deformation::SkinningInfluences;
use crate::scripting::{
    DeferredCallbackHostPhase,
    runtime_config::{MittensApi, MittensBinding},
};
use meow_meow_script as mms;

pub(crate) fn register(builder: &mut mms::RuntimeSpecBuilder<MittensBinding>) {
    builder.namespace("GraphicsSettings", |namespace| {
        namespace.namespace("destruction", |destruction| {
            destruction.api(
                "detailed",
                mms::ValueSignature::new([], mms::ValueType::Bool),
                MittensBinding::Api(MittensApi::DestructionDetailGet),
            );
            destruction.api(
                "set_detailed",
                mms::ValueSignature::new([mms::ValueType::Bool], mms::ValueType::Null),
                MittensBinding::Api(MittensApi::DestructionDetailSet),
            );
        });
        namespace.namespace("lod", |lod| {
            lod.api(
                "distance_scale",
                mms::ValueSignature::new([], mms::ValueType::F32),
                MittensBinding::Api(MittensApi::LodDistanceScaleGet),
            );
            lod.api(
                "set_distance_scale",
                mms::ValueSignature::new([mms::ValueType::F32], mms::ValueType::Null),
                MittensBinding::Api(MittensApi::LodDistanceScaleSet),
            );
        });
        namespace.namespace("rooms", |rooms| {
            rooms.api(
                "load_offset",
                mms::ValueSignature::new([], mms::ValueType::I32),
                MittensBinding::Api(MittensApi::RoomLoadOffsetGet),
            );
            rooms.api(
                "set_load_offset",
                mms::ValueSignature::new([mms::ValueType::I32], mms::ValueType::Null),
                MittensBinding::Api(MittensApi::RoomLoadOffsetSet),
            );
        });
        namespace.namespace("glow", |glow| {
            glow.api(
                "layer_scale",
                mms::ValueSignature::new([], mms::ValueType::F32),
                MittensBinding::Api(MittensApi::GlowLayerScaleGet),
            );
            glow.api(
                "set_layer_scale",
                mms::ValueSignature::new([mms::ValueType::F32], mms::ValueType::Null),
                MittensBinding::Api(MittensApi::GlowLayerScaleSet),
            );
        });
        namespace.namespace("skinning", |skinning| {
            skinning.api(
                "influences",
                mms::ValueSignature::new([], mms::ValueType::I32),
                MittensBinding::Api(MittensApi::SkinningInfluencesGet),
            );
            skinning.api(
                "set_influences",
                mms::ValueSignature::new([mms::ValueType::I32], mms::ValueType::Null),
                MittensBinding::Api(MittensApi::SkinningInfluencesSet),
            );
        });
        namespace.namespace("refresh_rate", |rate| {
            rate.api(
                "info",
                mms::ValueSignature::new([], mms::ValueType::Table),
                MittensBinding::Api(MittensApi::XrRefreshRateInfo),
            );
            rate.api(
                "set_hz",
                mms::ValueSignature::new([mms::ValueType::F32], mms::ValueType::Null),
                MittensBinding::Api(MittensApi::XrRefreshRateSet),
            );
        });
        namespace.namespace("resolution", |resolution| {
            resolution.api(
                "info",
                mms::ValueSignature::new([], mms::ValueType::Any),
                MittensBinding::Api(MittensApi::XrResolutionInfo),
            );
        });
        namespace.namespace("foveation", |foveation| {
            foveation.api(
                "status",
                mms::ValueSignature::new(vec![], mms::ValueType::String),
                MittensBinding::Api(MittensApi::FoveationStatus),
            );
            foveation.api(
                "applied_quality",
                mms::ValueSignature::new(vec![], mms::ValueType::Any),
                MittensBinding::Api(MittensApi::FoveationAppliedQuality),
            );
            foveation.api(
                "quality",
                mms::ValueSignature::new(vec![mms::ValueType::String], mms::ValueType::Null),
                MittensBinding::Api(MittensApi::FoveationQualitySet),
            );
            foveation.api(
                "quality_level",
                mms::ValueSignature::new(vec![], mms::ValueType::String),
                MittensBinding::Api(MittensApi::FoveationQualityGet),
            );
        });
        namespace.namespace("bloom", |bloom| {
            bloom.api(
                "toggle",
                mms::ValueSignature::new(vec![mms::ValueType::Bool], mms::ValueType::Null),
                MittensBinding::Api(MittensApi::BloomToggle),
            );
            bloom.api(
                "enabled",
                mms::ValueSignature::new(vec![], mms::ValueType::Bool),
                MittensBinding::Api(MittensApi::BloomEnabled),
            );
            bloom.api(
                "layers",
                mms::ValueSignature::new(vec![mms::ValueType::I32], mms::ValueType::Null),
                MittensBinding::Api(MittensApi::BloomLayers),
            );
            bloom.api(
                "layer_count",
                mms::ValueSignature::new(vec![], mms::ValueType::I32),
                MittensBinding::Api(MittensApi::BloomLayerCount),
            );
        });
        namespace.namespace("reflections", |reflections| {
            reflections.api(
                "toggle",
                mms::ValueSignature::new(vec![mms::ValueType::Bool], mms::ValueType::Null),
                MittensBinding::Api(MittensApi::ReflectionsToggle),
            );
            reflections.api(
                "enabled",
                mms::ValueSignature::new(vec![], mms::ValueType::Bool),
                MittensBinding::Api(MittensApi::ReflectionsEnabled),
            );
        });
        namespace.namespace("mirrors", |mirrors| {
            mirrors.api(
                "toggle",
                mms::ValueSignature::new(vec![mms::ValueType::Bool], mms::ValueType::Null),
                MittensBinding::Api(MittensApi::MirrorsToggle),
            );
            mirrors.api(
                "enabled",
                mms::ValueSignature::new(vec![], mms::ValueType::Bool),
                MittensBinding::Api(MittensApi::MirrorsEnabled),
            );
            mirrors.api(
                "quality",
                mms::ValueSignature::new(vec![mms::ValueType::I32], mms::ValueType::Null),
                MittensBinding::Api(MittensApi::MirrorsQuality),
            );
            mirrors.api(
                "quality_override",
                mms::ValueSignature::new(vec![], mms::ValueType::Any),
                MittensBinding::Api(MittensApi::MirrorsQualityOverride),
            );
            mirrors.api(
                "reset_quality",
                mms::ValueSignature::new(vec![], mms::ValueType::Null),
                MittensBinding::Api(MittensApi::MirrorsResetQuality),
            );
        });
        namespace.namespace("secondary_motion", |motion| {
            motion.api(
                "toggle",
                mms::ValueSignature::new(vec![mms::ValueType::Bool], mms::ValueType::Null),
                MittensBinding::Api(MittensApi::SecondaryMotionToggle),
            );
            motion.api(
                "enabled",
                mms::ValueSignature::new(vec![], mms::ValueType::Bool),
                MittensBinding::Api(MittensApi::SecondaryMotionEnabled),
            );
            motion.api(
                "pause",
                mms::ValueSignature::new(vec![mms::ValueType::Bool], mms::ValueType::Null),
                MittensBinding::Api(MittensApi::SecondaryMotionPause),
            );
            motion.api(
                "paused",
                mms::ValueSignature::new(vec![], mms::ValueType::Bool),
                MittensBinding::Api(MittensApi::SecondaryMotionPaused),
            );
        });
    });
}

pub(crate) fn supports(api: MittensApi) -> bool {
    matches!(
        api,
        MittensApi::MirrorsToggle
            | MittensApi::MirrorsEnabled
            | MittensApi::MirrorsQuality
            | MittensApi::MirrorsQualityOverride
            | MittensApi::MirrorsResetQuality
            | MittensApi::ReflectionsToggle
            | MittensApi::ReflectionsEnabled
            | MittensApi::BloomToggle
            | MittensApi::BloomEnabled
            | MittensApi::BloomLayers
            | MittensApi::BloomLayerCount
            | MittensApi::SecondaryMotionToggle
            | MittensApi::SecondaryMotionEnabled
            | MittensApi::SecondaryMotionPause
            | MittensApi::SecondaryMotionPaused
            | MittensApi::FoveationQualitySet
            | MittensApi::DestructionDetailGet
            | MittensApi::DestructionDetailSet
            | MittensApi::LodDistanceScaleGet
            | MittensApi::LodDistanceScaleSet
            | MittensApi::RoomLoadOffsetGet
            | MittensApi::RoomLoadOffsetSet
            | MittensApi::GlowLayerScaleGet
            | MittensApi::GlowLayerScaleSet
            | MittensApi::SkinningInfluencesGet
            | MittensApi::SkinningInfluencesSet
            | MittensApi::XrRefreshRateInfo
            | MittensApi::XrRefreshRateSet
            | MittensApi::XrResolutionInfo
            | MittensApi::FoveationQualityGet
            | MittensApi::FoveationStatus
            | MittensApi::FoveationAppliedQuality
    )
}

impl MittensHost<'_, '_> {
    pub(super) fn invoke_graphics_settings(
        &mut self,
        api: MittensApi,
        args: Vec<mms::TransportValue>,
    ) -> Result<mms::HostResponse, mms::HostError> {
        use mms::HostResponse as S;
        match &MittensBinding::Api(api) {
            MittensBinding::Api(MittensApi::XrResolutionInfo) => {
                use mms::TransportValue as V;
                let operation = "GraphicsSettings.resolution.info";
                if !args.is_empty() {
                    return Err(mms::HostError::failure(operation, "expects no arguments"));
                }
                let settings = self.graphics_settings.as_deref().ok_or_else(|| {
                    mms::HostError::unavailable(operation, "graphics settings service is unavailable")
                })?;
                let Some(info) = settings.xr_resolution_info() else {
                    return Ok(S::Transport(V::Null));
                };
                let size = |extent: [u32; 2]| V::Array(extent.map(|px| V::Number(f64::from(px))).into());
                Ok(S::Transport(V::Table(vec![
                    ("recommended".into(), size(info.recommended)),
                    ("maximum".into(), size(info.maximum())),
                    ("view_maximum".into(), size(info.view_maximum)),
                    ("swapchain_maximum".into(), size(info.swapchain_maximum)),
                    ("active".into(), info.active.map_or(V::Null, size)),
                    ("suggested".into(), V::Array(info.suggestions().into_iter().map(size).collect())),
                ])))
            }
            MittensBinding::Api(api @ (MittensApi::XrRefreshRateInfo | MittensApi::XrRefreshRateSet)) => {
                use mms::TransportValue as V;
                let operation = "GraphicsSettings.refresh_rate";
                let settings = self.graphics_settings.as_deref_mut().ok_or_else(|| {
                    mms::HostError::unavailable(operation, "graphics settings service is unavailable")
                })?;
                match (api, args.as_slice()) {
                    (MittensApi::XrRefreshRateInfo, []) => {
                        let feedback = settings.xr_refresh_feedback();
                        let hz = |value: Option<f32>| value.map_or(V::Null, |x| V::Number(f64::from(x)));
                        Ok(S::Transport(V::Table(vec![
                            ("override_hz".into(), hz(settings.xr_refresh_override_hz())),
                            ("requested_hz".into(), hz(feedback.requested_hz)),
                            ("current_hz".into(), hz(feedback.current_hz)),
                            ("supported_hz".into(), V::Array(feedback.supported_hz.iter().map(|&x| V::Number(f64::from(x))).collect())),
                            ("rejected".into(), V::Bool(feedback.rejected)),
                        ])))
                    }
                    (MittensApi::XrRefreshRateSet, [V::Number(value)]) => {
                        if self.deferred_callback_phase != Some(DeferredCallbackHostPhase::Audio) {
                            settings.set_xr_refresh_override_hz(*value as f32, self.emit)
                                .map_err(|error| mms::HostError::failure(operation, error))?;
                        }
                        Ok(S::Unit)
                    }
                    _ => Err(mms::HostError::failure(operation, "info() or set_hz(number) expected")),
                }
            }
            MittensBinding::Api(
                api @ (MittensApi::SkinningInfluencesGet | MittensApi::SkinningInfluencesSet),
            ) => {
                let operation = "GraphicsSettings.skinning";
                let settings = self.graphics_settings.as_deref_mut().ok_or_else(|| {
                    mms::HostError::unavailable(operation, "graphics settings service is unavailable")
                })?;
                match (api, args.as_slice()) {
                    (MittensApi::SkinningInfluencesGet, []) => Ok(S::Transport(
                        mms::TransportValue::Number(settings.skinning_influences() as u32 as f64),
                    )),
                    (MittensApi::SkinningInfluencesSet, [mms::TransportValue::Number(value)]) => {
                        let influences = match *value {
                            2.0 => SkinningInfluences::Two,
                            4.0 => SkinningInfluences::Four,
                            _ => return Err(mms::HostError::failure(operation, "expects 2 or 4 influences")),
                        };
                        if self.deferred_callback_phase != Some(DeferredCallbackHostPhase::Audio) {
                            settings.set_skinning_influences(influences, self.emit);
                        }
                        Ok(S::Unit)
                    }
                    _ => Err(mms::HostError::failure(operation, "influences() or set_influences(2 or 4) expected")),
                }
            }
            MittensBinding::Api(api @ (MittensApi::DestructionDetailGet | MittensApi::DestructionDetailSet)) => {
                let operation = "GraphicsSettings.destruction";
                let settings = self.graphics_settings.as_deref_mut().ok_or_else(|| {
                    mms::HostError::unavailable(operation, "graphics settings service is unavailable")
                })?;
                match (api, args.as_slice()) {
                    (MittensApi::DestructionDetailGet, []) => Ok(S::Transport(
                        mms::TransportValue::Bool(settings.detailed_destruction()),
                    )),
                    (MittensApi::DestructionDetailSet, [mms::TransportValue::Bool(value)]) => {
                        if self.deferred_callback_phase != Some(DeferredCallbackHostPhase::Audio) {
                            settings.set_detailed_destruction(*value, self.emit);
                        }
                        Ok(S::Unit)
                    }
                    _ => Err(mms::HostError::failure(operation, "detailed() or set_detailed(boolean) expected")),
                }
            }
            MittensBinding::Api(api @ (MittensApi::LodDistanceScaleGet | MittensApi::LodDistanceScaleSet)) => {
                let operation = "GraphicsSettings.lod";
                let settings = self.graphics_settings.as_deref_mut().ok_or_else(|| {
                    mms::HostError::unavailable(operation, "graphics settings service is unavailable")
                })?;
                match (api, args.as_slice()) {
                    (MittensApi::LodDistanceScaleGet, []) => Ok(S::Transport(
                        mms::TransportValue::Number(settings.lod_distance_scale() as f64),
                    )),
                    (MittensApi::LodDistanceScaleSet, [mms::TransportValue::Number(value)]) if value.is_finite() => {
                        if self.deferred_callback_phase != Some(DeferredCallbackHostPhase::Audio) {
                            settings.set_lod_distance_scale(*value as f32, self.emit);
                        }
                        Ok(S::Unit)
                    }
                    _ => Err(mms::HostError::failure(operation, "distance_scale() or set_distance_scale(number) expected")),
                }
            }
            MittensBinding::Api(api @ (MittensApi::RoomLoadOffsetGet | MittensApi::RoomLoadOffsetSet)) => {
                let operation = "GraphicsSettings.rooms";
                let settings = self.graphics_settings.as_deref_mut().ok_or_else(|| {
                    mms::HostError::unavailable(operation, "graphics settings service is unavailable")
                })?;
                match (api, args.as_slice()) {
                    (MittensApi::RoomLoadOffsetGet, []) => Ok(S::Transport(
                        mms::TransportValue::Number(settings.room_load_offset() as f64),
                    )),
                    (MittensApi::RoomLoadOffsetSet, [mms::TransportValue::Number(value)]) if value.is_finite() => {
                        if self.deferred_callback_phase != Some(DeferredCallbackHostPhase::Audio) {
                            settings.set_room_load_offset(value.round() as i32, self.emit);
                        }
                        Ok(S::Unit)
                    }
                    _ => Err(mms::HostError::failure(operation, "load_offset() or set_load_offset(integer) expected")),
                }
            }
            MittensBinding::Api(api @ (MittensApi::GlowLayerScaleGet | MittensApi::GlowLayerScaleSet)) => {
                let operation = "GraphicsSettings.glow";
                let settings = self.graphics_settings.as_deref_mut().ok_or_else(|| {
                    mms::HostError::unavailable(operation, "graphics settings service is unavailable")
                })?;
                match (api, args.as_slice()) {
                    (MittensApi::GlowLayerScaleGet, []) => Ok(S::Transport(
                        mms::TransportValue::Number(settings.glow_layer_scale() as f64),
                    )),
                    (MittensApi::GlowLayerScaleSet, [mms::TransportValue::Number(value)]) if value.is_finite() => {
                        if self.deferred_callback_phase != Some(DeferredCallbackHostPhase::Audio) {
                            settings.set_glow_layer_scale(*value as f32, self.emit);
                        }
                        Ok(S::Unit)
                    }
                    _ => Err(mms::HostError::failure(operation, "layer_scale() or set_layer_scale(number) expected")),
                }
            }
            MittensBinding::Api(
                api @ (MittensApi::FoveationStatus | MittensApi::FoveationAppliedQuality),
            ) => {
                let operation = "GraphicsSettings.foveation";
                if !args.is_empty() {
                    return Err(mms::HostError::failure(operation, "expects no arguments"));
                }
                let settings = self.graphics_settings.as_deref().ok_or_else(|| {
                    mms::HostError::unavailable(
                        operation,
                        "graphics settings service is unavailable",
                    )
                })?;
                let feedback = settings.foveation_feedback();
                let value = if *api == MittensApi::FoveationStatus {
                    mms::TransportValue::String(feedback.status.as_str().into())
                } else {
                    feedback
                        .applied
                        .map(|quality| mms::TransportValue::String(quality.as_str().into()))
                        .unwrap_or(mms::TransportValue::Null)
                };
                Ok(S::Transport(value))
            }
            MittensBinding::Api(MittensApi::ReflectionsToggle) => {
                let [mms::TransportValue::Bool(enabled)] = args.as_slice() else {
                    return Err(mms::HostError::failure(
                        "GraphicsSettings.reflections.toggle",
                        "expects one boolean",
                    ));
                };
                let settings = self.graphics_settings.as_deref_mut().ok_or_else(|| {
                    mms::HostError::unavailable(
                        "GraphicsSettings.reflections.toggle",
                        "graphics settings service is unavailable",
                    )
                })?;
                if self.deferred_callback_phase != Some(DeferredCallbackHostPhase::Audio) {
                    settings.set_reflections_enabled(*enabled, self.emit);
                }
                Ok(S::Unit)
            }
            MittensBinding::Api(MittensApi::ReflectionsEnabled) => {
                if !args.is_empty() {
                    return Err(mms::HostError::failure(
                        "GraphicsSettings.reflections.enabled",
                        "expects no arguments",
                    ));
                }
                let settings = self.graphics_settings.as_deref().ok_or_else(|| {
                    mms::HostError::unavailable(
                        "GraphicsSettings.reflections.enabled",
                        "graphics settings service is unavailable",
                    )
                })?;
                Ok(S::Transport(mms::TransportValue::Bool(
                    settings.reflections_enabled(),
                )))
            }
            MittensBinding::Api(MittensApi::MirrorsToggle) => {
                let [mms::TransportValue::Bool(enabled)] = args.as_slice() else {
                    return Err(mms::HostError::failure(
                        "GraphicsSettings.mirrors.toggle",
                        "expects one boolean",
                    ));
                };
                let settings = self.graphics_settings.as_deref_mut().ok_or_else(|| {
                    mms::HostError::unavailable(
                        "GraphicsSettings.mirrors.toggle",
                        "graphics settings service is unavailable",
                    )
                })?;
                if self.deferred_callback_phase != Some(DeferredCallbackHostPhase::Audio) {
                    settings.set_mirrors_enabled(*enabled, self.emit);
                }
                Ok(S::Unit)
            }
            MittensBinding::Api(MittensApi::MirrorsEnabled) => {
                if !args.is_empty() {
                    return Err(mms::HostError::failure(
                        "GraphicsSettings.mirrors.enabled",
                        "expects no arguments",
                    ));
                }
                let settings = self.graphics_settings.as_deref().ok_or_else(|| {
                    mms::HostError::unavailable(
                        "GraphicsSettings.mirrors.enabled",
                        "graphics settings service is unavailable",
                    )
                })?;
                Ok(S::Transport(mms::TransportValue::Bool(
                    settings.mirrors_enabled(),
                )))
            }
            MittensBinding::Api(MittensApi::MirrorsQuality) => {
                let [mms::TransportValue::Number(quality)] = args.as_slice() else {
                    return Err(mms::HostError::failure(
                        "GraphicsSettings.mirrors.quality",
                        "expects one i32",
                    ));
                };
                if !quality.is_finite()
                    || quality.fract() != 0.0
                    || *quality < i32::MIN as f64
                    || *quality > i32::MAX as f64
                {
                    return Err(mms::HostError::failure(
                        "GraphicsSettings.mirrors.quality",
                        "expects one i32",
                    ));
                }
                let settings = self.graphics_settings.as_deref_mut().ok_or_else(|| {
                    mms::HostError::unavailable(
                        "GraphicsSettings.mirrors.quality",
                        "graphics settings service is unavailable",
                    )
                })?;
                if self.deferred_callback_phase != Some(DeferredCallbackHostPhase::Audio) {
                    settings.set_mirror_quality(*quality as i32, self.emit);
                }
                Ok(S::Unit)
            }
            MittensBinding::Api(
                api @ (MittensApi::MirrorsQualityOverride | MittensApi::MirrorsResetQuality),
            ) => {
                let reset = *api == MittensApi::MirrorsResetQuality;
                let operation = if reset {
                    "GraphicsSettings.mirrors.reset_quality"
                } else {
                    "GraphicsSettings.mirrors.quality_override"
                };
                if !args.is_empty() {
                    return Err(mms::HostError::failure(operation, "expects no arguments"));
                }
                let settings = self.graphics_settings.as_deref_mut().ok_or_else(|| {
                    mms::HostError::unavailable(
                        operation,
                        "graphics settings service is unavailable",
                    )
                })?;
                if reset {
                    if self.deferred_callback_phase != Some(DeferredCallbackHostPhase::Audio) {
                        settings.reset_mirror_quality(self.emit);
                    }
                    Ok(S::Unit)
                } else {
                    Ok(S::Transport(
                        settings
                            .mirror_quality_override()
                            .map(|q| mms::TransportValue::Number(q as f64))
                            .unwrap_or(mms::TransportValue::Null),
                    ))
                }
            }
            MittensBinding::Api(
                api @ (MittensApi::BloomToggle
                | MittensApi::BloomEnabled
                | MittensApi::BloomLayers
                | MittensApi::BloomLayerCount),
            ) => {
                let settings = self.graphics_settings.as_deref_mut().ok_or_else(|| {
                    mms::HostError::unavailable(
                        "GraphicsSettings.bloom",
                        "graphics settings service is unavailable",
                    )
                })?;
                match api {
                    MittensApi::BloomEnabled => Ok(S::Transport(mms::TransportValue::Bool(
                        settings.bloom_enabled(),
                    ))),
                    MittensApi::BloomLayerCount => Ok(S::Transport(mms::TransportValue::Number(
                        settings.bloom_layers() as f64,
                    ))),
                    MittensApi::BloomToggle => {
                        let [mms::TransportValue::Bool(value)] = args.as_slice() else {
                            return Err(mms::HostError::failure(
                                "GraphicsSettings.bloom.toggle",
                                "expects one boolean",
                            ));
                        };
                        if self.deferred_callback_phase != Some(DeferredCallbackHostPhase::Audio) {
                            settings.set_bloom_enabled(*value, self.emit);
                        }
                        Ok(S::Unit)
                    }
                    MittensApi::BloomLayers => {
                        let [mms::TransportValue::Number(value)] = args.as_slice() else {
                            return Err(mms::HostError::failure(
                                "GraphicsSettings.bloom.layers",
                                "expects an integer in [1,6]",
                            ));
                        };
                        if !value.is_finite()
                            || value.fract() != 0.0
                            || !(1.0..=6.0).contains(value)
                        {
                            return Err(mms::HostError::failure(
                                "GraphicsSettings.bloom.layers",
                                "expects an integer in [1,6]",
                            ));
                        }
                        if self.deferred_callback_phase != Some(DeferredCallbackHostPhase::Audio) {
                            settings
                                .set_bloom_layers(*value as u32, self.emit)
                                .map_err(|e| {
                                    mms::HostError::failure("GraphicsSettings.bloom.layers", e)
                                })?;
                        }
                        Ok(S::Unit)
                    }
                    _ => unreachable!(),
                }
            }
            MittensBinding::Api(MittensApi::SecondaryMotionToggle) => {
                let [mms::TransportValue::Bool(enabled)] = args.as_slice() else {
                    return Err(mms::HostError::failure(
                        "GraphicsSettings.secondary_motion.toggle",
                        "expects one boolean",
                    ));
                };
                let settings = self.graphics_settings.as_deref_mut().ok_or_else(|| {
                    mms::HostError::unavailable(
                        "GraphicsSettings.secondary_motion.toggle",
                        "graphics settings service is unavailable",
                    )
                })?;
                if self.deferred_callback_phase != Some(DeferredCallbackHostPhase::Audio) {
                    settings.set_secondary_motion_enabled(*enabled, self.emit);
                }
                Ok(S::Unit)
            }
            MittensBinding::Api(MittensApi::SecondaryMotionEnabled) => {
                if !args.is_empty() {
                    return Err(mms::HostError::failure(
                        "GraphicsSettings.secondary_motion.enabled",
                        "expects no arguments",
                    ));
                }
                let settings = self.graphics_settings.as_deref().ok_or_else(|| {
                    mms::HostError::unavailable(
                        "GraphicsSettings.secondary_motion.enabled",
                        "graphics settings service is unavailable",
                    )
                })?;
                Ok(S::Transport(mms::TransportValue::Bool(
                    settings.secondary_motion_enabled(),
                )))
            }
            MittensBinding::Api(MittensApi::SecondaryMotionPause) => {
                let [mms::TransportValue::Bool(paused)] = args.as_slice() else {
                    return Err(mms::HostError::failure(
                        "GraphicsSettings.secondary_motion.pause",
                        "expects one boolean",
                    ));
                };
                let settings = self.graphics_settings.as_deref_mut().ok_or_else(|| {
                    mms::HostError::unavailable(
                        "GraphicsSettings.secondary_motion.pause",
                        "graphics settings service is unavailable",
                    )
                })?;
                if self.deferred_callback_phase != Some(DeferredCallbackHostPhase::Audio) {
                    settings.set_secondary_motion_paused(*paused, self.emit);
                }
                Ok(S::Unit)
            }
            MittensBinding::Api(MittensApi::SecondaryMotionPaused) => {
                if !args.is_empty() {
                    return Err(mms::HostError::failure(
                        "GraphicsSettings.secondary_motion.paused",
                        "expects no arguments",
                    ));
                }
                let settings = self.graphics_settings.as_deref().ok_or_else(|| {
                    mms::HostError::unavailable(
                        "GraphicsSettings.secondary_motion.paused",
                        "graphics settings service is unavailable",
                    )
                })?;
                Ok(S::Transport(mms::TransportValue::Bool(
                    settings.secondary_motion_paused(),
                )))
            }
            MittensBinding::Api(MittensApi::FoveationQualitySet) => {
                let operation = "GraphicsSettings.foveation.quality";
                let [mms::TransportValue::String(value)] = args.as_slice() else {
                    return Err(mms::HostError::failure(
                        operation,
                        "expects off, low, medium or high",
                    ));
                };
                let quality = crate::engine::ecs::system::graphics_settings_system::XrFoveationQuality::parse(value)
                    .ok_or_else(|| mms::HostError::failure(operation, "expects off, low, medium or high"))?;
                let settings = self.graphics_settings.as_deref_mut().ok_or_else(|| {
                    mms::HostError::unavailable(
                        operation,
                        "graphics settings service is unavailable",
                    )
                })?;
                settings.set_foveation_quality(quality, self.emit);
                Ok(S::Unit)
            }
            MittensBinding::Api(MittensApi::FoveationQualityGet) => {
                let operation = "GraphicsSettings.foveation.quality_level";
                if !args.is_empty() {
                    return Err(mms::HostError::failure(operation, "expects no arguments"));
                }
                let settings = self.graphics_settings.as_deref().ok_or_else(|| {
                    mms::HostError::unavailable(
                        operation,
                        "graphics settings service is unavailable",
                    )
                })?;
                Ok(S::Transport(mms::TransportValue::String(
                    settings.foveation_quality().as_str().into(),
                )))
            }
            _ => Err(mms::HostError::failure(
                "GraphicsSettings",
                "unsupported graphics operation",
            )),
        }
    }
}
