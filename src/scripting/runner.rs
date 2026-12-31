use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use meow_meow_script as mms;

use crate::engine::ecs::{ComponentId, IntentValue, RxWorld, SignalEmitter, World};
use crate::engine::graphics::render_assets::RenderAssets;
use crate::scripting::object::Value;

/// The result of evaluating an MMS script: collected intents and any errors.
#[derive(Debug, Default)]
pub struct EvalOutput {
    pub intents: Vec<IntentValue>,
    pub errors: Vec<String>,
}

#[derive(Debug, Default, Clone, Copy)]
struct IdleMittensHost;

impl mms::Host for IdleMittensHost {}

/// A crate-runtime MMS session retained between engine frames.
///
/// The idle session owns script scopes, tables, and callbacks without
/// borrowing the engine. `service_callbacks` lends it a live Mittens host only
/// for the duration of queued callback evaluation.
pub(crate) struct RuntimeSpecSession {
    configured: Arc<crate::scripting::runtime_config::MittensRuntime>,
    session: Option<mms::Session<IdleMittensHost>>,
    callback_invocations: Arc<Mutex<Vec<mms::CallbackInvocation>>>,
    callback_delivery_enabled: Arc<AtomicBool>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DeferredCallbackMode {
    AudioOnly { beat_context: f64 },
    VisualOnly,
    /// The visual pass of a keyframe whose audio pass didn't run: its audio
    /// statements run here too.
    VisualWithAudio,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeferredCallbackError {
    ClosedSession,
    ForeignSession,
    StaleCallback,
    Evaluation(String),
}

impl std::fmt::Display for DeferredCallbackError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ClosedSession => f.write_str("Mittens RuntimeSpec session is closed"),
            Self::ForeignSession => f.write_str("deferred callback belongs to another MMS session"),
            Self::StaleCallback => f.write_str("deferred callback is stale"),
            Self::Evaluation(error) => f.write_str(error),
        }
    }
}

impl RuntimeSpecSession {
    /// Create a retained RuntimeSpec session and evaluate its initial source
    /// through a caller-supplied, short-lived Mittens host lease.
    ///
    /// This is the canonical entry point.  The session retains only MMS state;
    /// the caller owns construction of the live engine host for this operation.
    pub(crate) fn start_at_path_with_host(
        source: &str,
        path: &str,
        host: crate::scripting::host::MittensHost<'_, '_>,
    ) -> Result<Self, String> {
        Self::start_with_source_id_and_host(source, Some(source_identity(path)?), host)
    }

    /// Like [`Self::start_at_path_with_host`], with an already-resolved root
    /// source identity. `None` is appropriate only for source which cannot
    /// perform relative imports.
    pub(crate) fn start_with_source_id_and_host(
        source: &str,
        source_id: Option<mms::SourceId>,
        host: crate::scripting::host::MittensHost<'_, '_>,
    ) -> Result<Self, String> {
        let configured = Arc::new(
            crate::scripting::runtime_config::build_mittens_runtime()
                .map_err(|error| format!("Mittens RuntimeSpec build failed: {error}"))?,
        );
        Self::start_with_runtime_and_host(configured, source, source_id, host)
    }

    /// Start with a shared immutable runtime configuration and one host lease.
    pub(crate) fn start_with_runtime_and_host(
        configured: Arc<crate::scripting::runtime_config::MittensRuntime>,
        source: &str,
        source_id: Option<mms::SourceId>,
        host: crate::scripting::host::MittensHost<'_, '_>,
    ) -> Result<Self, String> {
        let callback_invocations = Arc::new(Mutex::new(Vec::new()));
        let callback_delivery_enabled = Arc::new(AtomicBool::new(true));
        let session = new_session(&configured);
        let mut retained = Self {
            configured,
            session: Some(session),
            callback_invocations,
            callback_delivery_enabled,
        };
        retained.evaluate_with_host(host, source, source_id)?;
        Ok(retained)
    }

    /// Evaluate source against one live host lease. The lease is consumed
    /// before this call returns and is never retained in the session.
    pub(crate) fn evaluate_with_host(
        &mut self,
        host: crate::scripting::host::MittensHost<'_, '_>,
        source: &str,
        source_id: Option<mms::SourceId>,
    ) -> Result<(), String> {
        let Some(idle) = self.session.take() else {
            return Err("Mittens RuntimeSpec session is closed".into());
        };
        let host = host
            .with_bindings(self.configured.bindings())
            .with_callback_invocations(Arc::clone(&self.callback_invocations))
            .with_callback_delivery_enabled(Arc::clone(&self.callback_delivery_enabled));
        let (idle, result) = idle.with_host(host, |session| {
            session.eval_with_source_id(source, source_id)
        });
        self.session = Some(idle);
        result.map(|_| ()).map_err(|error| error.to_string())
    }

    /// Invoke a keyframe callback with one live host lease. Intent collection
    /// belongs to that lease's owner, so the engine may apply phase filtering
    /// without making MMS aware of audio or visual systems.
    pub(crate) fn invoke_keyframe_callback_with_host(
        &mut self,
        callback_ref: mms::SessionCallbackRef,
        effect_profile: mms::KeyframeEffectProfile,
        mode: DeferredCallbackMode,
        host: crate::scripting::host::MittensHost<'_, '_>,
    ) -> Result<(), DeferredCallbackError> {
        let _script_timing = crate::engine::frame_timings::scope(crate::engine::frame_timings::Part::Script);
        let permitted = match mode {
            DeferredCallbackMode::AudioOnly { .. } => effect_profile.runs_in_audio_phase(),
            DeferredCallbackMode::VisualOnly => effect_profile.runs_in_visual_phase(),
            DeferredCallbackMode::VisualWithAudio => effect_profile != mms::KeyframeEffectProfile::None,
        };
        if !permitted {
            return Ok(());
        }
        self.invoke_deferred_callback_with_host(callback_ref, mode, host)
    }

    /// Invoke a retained keyframe callback only in a phase its session-owned
    /// profile permits.  The engine supplies the opaque reference and plain
    /// metadata only; it never inspects or re-analyzes the callback body.
    /// Test-only compatibility adapter for older low-level session tests.
    /// Production RuntimeSpec paths use the host-lease method above.
    #[cfg(test)]
    pub(crate) fn invoke_keyframe_callback(
        &mut self,
        callback_ref: mms::SessionCallbackRef,
        effect_profile: mms::KeyframeEffectProfile,
        mode: DeferredCallbackMode,
        world: &mut World,
        rx: &mut RxWorld,
        render_assets: Option<&mut RenderAssets>,
        emit: &mut dyn SignalEmitter,
    ) -> Result<Vec<IntentValue>, DeferredCallbackError> {
        let permitted = match mode {
            DeferredCallbackMode::AudioOnly { .. } => effect_profile.runs_in_audio_phase(),
            DeferredCallbackMode::VisualOnly => effect_profile.runs_in_visual_phase(),
            DeferredCallbackMode::VisualWithAudio => effect_profile != mms::KeyframeEffectProfile::None,
        };
        if !permitted {
            return Ok(Vec::new());
        }
        self.invoke_deferred_callback(callback_ref, mode, world, rx, render_assets, emit)
    }

    /// Start a retained MMS execution using the default Mittens runtime.
    ///
    /// This compatibility convenience preserves the original immediate
    /// intent result. New callers that need a canonical root source identity
    /// should use [`Self::start_at_path`] or [`Self::start_with_source_id`].
    #[cfg(test)]
    pub(crate) fn start(
        source: &str,
        world: &mut World,
        rx: &mut RxWorld,
        render_assets: Option<&mut RenderAssets>,
        emit: &mut dyn SignalEmitter,
    ) -> Result<(Self, Vec<IntentValue>), String> {
        let configured = Arc::new(
            crate::scripting::runtime_config::build_mittens_runtime()
                .map_err(|error| format!("Mittens RuntimeSpec build failed: {error}"))?,
        );
        let (session, output) =
            Self::start_with_runtime(configured, source, None, world, rx, render_assets, emit)?;
        Ok((session, output.intents))
    }

    /// Start a retained execution whose root source is `path`.
    ///
    /// The path is canonicalized before evaluation, so nested imports are
    /// resolved relative to the source rather than the process working
    /// directory.
    #[cfg(test)]
    pub(crate) fn start_at_path(
        source: &str,
        path: &str,
        world: &mut World,
        rx: &mut RxWorld,
        render_assets: Option<&mut RenderAssets>,
        emit: &mut dyn SignalEmitter,
    ) -> Result<(Self, EvalOutput), String> {
        Self::start_with_source_id(
            source,
            Some(source_identity(path)?),
            world,
            rx,
            render_assets,
            emit,
        )
    }

    /// Start a retained execution with an explicit canonical root identity.
    ///
    /// Pass `None` only for source that cannot import relative modules.
    #[cfg(test)]
    pub(crate) fn start_with_source_id(
        source: &str,
        source_id: Option<mms::SourceId>,
        world: &mut World,
        rx: &mut RxWorld,
        render_assets: Option<&mut RenderAssets>,
        emit: &mut dyn SignalEmitter,
    ) -> Result<(Self, EvalOutput), String> {
        let configured = Arc::new(
            crate::scripting::runtime_config::build_mittens_runtime()
                .map_err(|error| format!("Mittens RuntimeSpec build failed: {error}"))?,
        );
        Self::start_with_runtime(
            configured,
            source,
            source_id,
            world,
            rx,
            render_assets,
            emit,
        )
    }

    /// Start a retained execution from a caller-provided configured runtime.
    ///
    /// A configured runtime is immutable and may be shared by independent
    /// sessions. Each returned session retains its own callbacks, module
    /// cache, captured tables, and source identity.
    #[cfg(test)]
    pub(crate) fn start_with_runtime(
        configured: Arc<crate::scripting::runtime_config::MittensRuntime>,
        source: &str,
        source_id: Option<mms::SourceId>,
        world: &mut World,
        rx: &mut RxWorld,
        render_assets: Option<&mut RenderAssets>,
        emit: &mut dyn SignalEmitter,
    ) -> Result<(Self, EvalOutput), String> {
        let callback_invocations = Arc::new(Mutex::new(Vec::new()));
        let callback_delivery_enabled = Arc::new(AtomicBool::new(true));
        let mut intents = Vec::new();
        let mut host = crate::scripting::host::MittensHost::new(world, emit, &mut intents)
            .with_rx(rx)
            .with_bindings(configured.bindings())
            .with_callback_invocations(Arc::clone(&callback_invocations))
            .with_callback_delivery_enabled(Arc::clone(&callback_delivery_enabled));
        if let Some(render_assets) = render_assets {
            host = host.with_render_assets(render_assets);
        }
        let session = new_session(&configured);
        let (session, evaluation) = session.with_host(host, |session| {
            session.eval_with_source_id(source, source_id)
        });
        evaluation.map_err(|error| error.to_string())?;

        Ok((
            Self {
                configured,
                session: Some(session),
                callback_invocations,
                callback_delivery_enabled,
            },
            EvalOutput {
                intents,
                errors: Vec::new(),
            },
        ))
    }

    /// Disable callback delivery and release the crate-owned session state.
    ///
    /// Existing engine-side Rx registrations become inert immediately. Their
    /// physical removal remains the responsibility of the owning engine
    /// lifecycle, but they cannot enqueue or execute callbacks after close.
    pub(crate) fn close(&mut self) {
        self.callback_delivery_enabled
            .store(false, Ordering::Release);
        self.callback_invocations.lock().unwrap().clear();
        self.session = None;
    }

    pub(crate) fn is_closed(&self) -> bool {
        self.session.is_none()
    }

    fn invoke_deferred_callback_with_host(
        &mut self,
        callback_ref: mms::SessionCallbackRef,
        mode: DeferredCallbackMode,
        host: crate::scripting::host::MittensHost<'_, '_>,
    ) -> Result<(), DeferredCallbackError> {
        let Some(idle) = self.session.take() else {
            return Err(DeferredCallbackError::ClosedSession);
        };
        if idle.handle() != callback_ref.session {
            self.session = Some(idle);
            return Err(DeferredCallbackError::ForeignSession);
        }

        let (host_phase, phase) = callback_phases(mode);
        let host = host
            .with_bindings(self.configured.bindings())
            .with_callback_invocations(Arc::clone(&self.callback_invocations))
            .with_callback_delivery_enabled(Arc::clone(&self.callback_delivery_enabled))
            .with_deferred_callback_phase(host_phase);
        let (idle, result) = idle.with_host(host, |session| {
            session.invoke_callback_in_phase(callback_ref.callback, Vec::new(), phase)
        });
        self.session = Some(idle);
        result.map(|_| ()).map_err(|error| match error {
            mms::EvalError::Host(error) if error.kind == mms::HostErrorKind::StaleHandle => {
                DeferredCallbackError::StaleCallback
            }
            error => DeferredCallbackError::Evaluation(error.to_string()),
        })
    }

    /// Invoke one component-owned callback immediately through its originating
    /// session. Calls raised by this callback remain in the ordinary queue and
    /// are not recursively serviced here.
    #[cfg(test)]
    pub(crate) fn invoke_deferred_callback(
        &mut self,
        callback_ref: mms::SessionCallbackRef,
        mode: DeferredCallbackMode,
        world: &mut World,
        rx: &mut RxWorld,
        render_assets: Option<&mut RenderAssets>,
        emit: &mut dyn SignalEmitter,
    ) -> Result<Vec<IntentValue>, DeferredCallbackError> {
        let Some(idle) = self.session.take() else {
            return Err(DeferredCallbackError::ClosedSession);
        };
        if idle.handle() != callback_ref.session {
            self.session = Some(idle);
            return Err(DeferredCallbackError::ForeignSession);
        }

        let mut intents = Vec::new();
        let (host_phase, phase) = callback_phases(mode);
        let mut host = crate::scripting::host::MittensHost::new(world, emit, &mut intents)
            .with_rx(rx)
            .with_bindings(self.configured.bindings())
            .with_callback_invocations(Arc::clone(&self.callback_invocations))
            .with_callback_delivery_enabled(Arc::clone(&self.callback_delivery_enabled))
            .with_deferred_callback_phase(host_phase);
        if let Some(render_assets) = render_assets {
            host = host.with_render_assets(render_assets);
        }
        let (idle, result) = idle.with_host(host, |session| {
            session.invoke_callback_in_phase(callback_ref.callback, Vec::new(), phase)
        });
        self.session = Some(idle);
        result.map_err(|error| match error {
            mms::EvalError::Host(error) if error.kind == mms::HostErrorKind::StaleHandle => {
                DeferredCallbackError::StaleCallback
            }
            error => DeferredCallbackError::Evaluation(error.to_string()),
        })?;

        intents.retain_mut(|intent| match mode {
            DeferredCallbackMode::AudioOnly { beat_context } => match intent {
                IntentValue::AudioSchedulePlay {
                    beat_context: context,
                    ..
                }
                | IntentValue::OscillatorScheduleSetPitch {
                    beat_context: context,
                    ..
                } => {
                    *context = Some(beat_context);
                    true
                }
                _ => false,
            },
            // Audio from the visual pass (sounds inside called functions)
            // plays now.
            DeferredCallbackMode::VisualOnly | DeferredCallbackMode::VisualWithAudio => true,
        });
        Ok(intents)
    }

    /// Drain callback invocations queued by Rx and run them against the live
    /// engine host. Script table and closure identity persist across calls.
    #[cfg(test)]
    pub(crate) fn service_callbacks(
        &mut self,
        world: &mut World,
        rx: &mut RxWorld,
        render_assets: Option<&mut RenderAssets>,
        emit: &mut dyn SignalEmitter,
    ) -> EvalOutput {
        if self.is_closed() {
            return EvalOutput {
                intents: Vec::new(),
                errors: vec!["Mittens RuntimeSpec session is closed".into()],
            };
        }
        let invocations = {
            let mut queued = self.callback_invocations.lock().unwrap();
            std::mem::take(&mut *queued)
        };
        if invocations.is_empty() {
            return EvalOutput::default();
        }

        let idle = self.session.take().expect("checked above");
        let mut intents = Vec::new();
        let mut host = crate::scripting::host::MittensHost::new(world, emit, &mut intents)
            .with_rx(rx)
            .with_bindings(self.configured.bindings())
            .with_callback_invocations(Arc::clone(&self.callback_invocations))
            .with_callback_delivery_enabled(Arc::clone(&self.callback_delivery_enabled));
        if let Some(render_assets) = render_assets {
            host = host.with_render_assets(render_assets);
        }
        let (idle, errors) = idle.with_host(host, |session| {
            let mut errors = Vec::new();
            for invocation in invocations {
                if let Err(error) = session.invoke_callback_invocation(invocation) {
                    errors.push(error.to_string());
                }
            }
            errors
        });
        self.session = Some(idle);

        EvalOutput { intents, errors }
    }
}

impl Drop for RuntimeSpecSession {
    fn drop(&mut self) {
        self.close();
    }
}

fn headers_to_value(headers: &[(String, String)]) -> Value {
    Value::Map(
        headers
            .iter()
            .map(|(name, value)| (name.clone(), Value::String(value.clone())))
            .collect(),
    )
}

fn hover_event_payload(
    pointer: ComponentId,
    raycaster: ComponentId,
    renderable: ComponentId,
) -> HashMap<String, Value> {
    [
        ("pointer", pointer, "pointer"),
        ("raycaster", raycaster, "Raycast"),
        ("renderable", renderable, "Renderable"),
    ]
    .into_iter()
    .map(|(name, id, kind)| {
        (
            name.into(),
            Value::ComponentObject {
                id,
                component_type: kind.into(),
            },
        )
    })
    .collect()
}

fn replicated_event_payload(id: &str, target: Option<ComponentId>) -> HashMap<String, Value> {
    let mut payload = HashMap::from([("id".to_string(), Value::String(id.to_string()))]);
    if let Some(target) = target {
        payload.insert(
            "target".into(),
            Value::ComponentObject {
                id: target,
                component_type: "transform".into(),
            },
        );
    }
    payload
}

fn grab_event_payload(pointer: ComponentId, target: ComponentId) -> HashMap<String, Value> {
    [
        ("pointer", pointer, "pointer"),
        ("target", target, "transform"),
    ]
    .into_iter()
    .map(|(name, id, kind)| {
        (
            name.into(),
            Value::ComponentObject {
                id,
                component_type: kind.into(),
            },
        )
    })
    .collect()
}

/// Evaluate through `meow-meow-script` using the strict crate-owned
/// Mittens `RuntimeSpec`, then service host effects against the live ECS.
///
/// This is the cutover entrypoint for the first component-spawn slice. It
/// intentionally does not fall back to the legacy evaluator.
pub fn eval_with_runtime_spec(
    source: &str,
    world: &mut World,
    rx: &mut RxWorld,
    render_assets: Option<&mut RenderAssets>,
    emit: &mut dyn SignalEmitter,
) -> EvalOutput {
    eval_with_runtime_spec_at_path(source, None, world, rx, render_assets, emit)
}

/// Like [`eval_with_runtime_spec`], while retaining the source path
/// needed for relative MMS imports.
pub fn eval_with_runtime_spec_at_path(
    source: &str,
    source_path: Option<&str>,
    world: &mut World,
    rx: &mut RxWorld,
    render_assets: Option<&mut RenderAssets>,
    emit: &mut dyn SignalEmitter,
) -> EvalOutput {
    let configured = match crate::scripting::runtime_config::build_mittens_runtime() {
        Ok(configured) => configured,
        Err(error) => {
            return EvalOutput {
                intents: Vec::new(),
                errors: vec![format!("Mittens RuntimeSpec build failed: {error}")],
            };
        }
    };

    let mut intents = Vec::new();
    let mut host = crate::scripting::host::MittensHost::new(world, emit, &mut intents)
        .with_rx(rx)
        .with_bindings(configured.bindings());
    if let Some(render_assets) = render_assets {
        host = host.with_render_assets(render_assets);
    }

    let source_id = match source_path {
        Some(path) => match source_identity(path) {
            Ok(identity) => Some(identity),
            Err(error) => {
                return EvalOutput {
                    intents,
                    errors: vec![error],
                };
            }
        },
        None => None,
    };
    let result = configured
        .runtime()
        .session(host)
        .eval_with_source_id(source, source_id)
        .map_err(|error| error.to_string());

    match result {
        Ok(_) => EvalOutput {
            intents,
            errors: Vec::new(),
        },
        Err(message) => EvalOutput {
            intents,
            errors: vec![message],
        },
    }
}

pub(crate) fn event_arg_value(signal: &crate::engine::ecs::Signal) -> Value {
    match signal.event.as_ref() {
        Some(crate::engine::ecs::EventSignal::RayIntersected {
            raycaster,
            renderable,
            t,
            origin,
            dir,
            normal,
        }) => {
            let vector = |values: [f32; 3]| {
                Value::Array(
                    values
                        .into_iter()
                        .map(|v| Value::Number(v as f64))
                        .collect(),
                )
            };
            Value::Map(HashMap::from([
                (
                    "raycaster".into(),
                    Value::ComponentObject {
                        id: *raycaster,
                        component_type: "Raycast".into(),
                    },
                ),
                (
                    "renderable".into(),
                    Value::ComponentObject {
                        id: *renderable,
                        component_type: "Renderable".into(),
                    },
                ),
                ("distance".into(), Value::Number(*t as f64)),
                ("origin".into(), vector(*origin)),
                ("direction".into(), vector(*dir)),
                (
                    "hit_point".into(),
                    vector(std::array::from_fn(|axis| origin[axis] + dir[axis] * t)),
                ),
                ("normal".into(), vector(*normal)),
            ]))
        }
        Some(crate::engine::ecs::EventSignal::RayMissed {
            raycaster,
            origin,
            dir,
            max_distance,
        }) => {
            let vector = |values: [f32; 3]| {
                Value::Array(
                    values
                        .into_iter()
                        .map(|v| Value::Number(v as f64))
                        .collect(),
                )
            };
            Value::Map(HashMap::from([
                (
                    "raycaster".into(),
                    Value::ComponentObject {
                        id: *raycaster,
                        component_type: "Raycast".into(),
                    },
                ),
                ("origin".into(), vector(*origin)),
                ("direction".into(), vector(*dir)),
                ("max_distance".into(), Value::Number(*max_distance as f64)),
            ]))
        }
        Some(crate::engine::ecs::EventSignal::AttachmentChanged {
            parent,
            parent_type,
            child,
            attached,
        }) => Value::Map(HashMap::from([
            (
                "parent".into(),
                Value::ComponentObject {
                    id: *parent,
                    component_type: (*parent_type).into(),
                },
            ),
            (
                "child".into(),
                Value::ComponentObject {
                    id: *child,
                    component_type: "Material".into(),
                },
            ),
            ("attached".into(), Value::Bool(*attached)),
        ])),
        Some(crate::engine::ecs::EventSignal::KeyDown(event))
        | Some(crate::engine::ecs::EventSignal::KeyUp(event))
        | Some(crate::engine::ecs::EventSignal::KeyPress(event)) => Value::Map(HashMap::from([
            (
                "code".to_string(),
                event
                    .code
                    .as_ref()
                    .map_or(Value::Null, |code| Value::String(code.clone())),
            ),
            ("key".to_string(), Value::String(event.key.clone())),
        ])),
        Some(crate::engine::ecs::EventSignal::MouseWheel { delta_x, delta_y })
        | Some(crate::engine::ecs::EventSignal::MouseLook { delta_x, delta_y }) => {
            Value::Map(HashMap::from([
                ("delta_x".to_string(), Value::Number(*delta_x as f64)),
                ("delta_y".to_string(), Value::Number(*delta_y as f64)),
            ]))
        }
        Some(crate::engine::ecs::EventSignal::MouseButtonDown { button })
        | Some(crate::engine::ecs::EventSignal::MouseButtonUp { button }) => {
            Value::Map(HashMap::from([("button".to_string(), Value::String(button.clone()))]))
        }
        Some(crate::engine::ecs::EventSignal::UdpSample { value }) => {
            Value::Map(HashMap::from([(
                "value".into(),
                crate::scripting::udp_channel_api::sample_value(value),
            )]))
        }
        Some(crate::engine::ecs::EventSignal::UdpState { ready, message }) => {
            Value::Map(HashMap::from([
                ("ready".into(), Value::Bool(*ready)),
                ("message".into(), Value::String(message.clone())),
            ]))
        }
        Some(crate::engine::ecs::EventSignal::FrameTick { dt_sec }) => {
            Value::Map(HashMap::from([(
                "dt_sec".to_string(),
                Value::Number(*dt_sec as f64),
            )]))
        }
        Some(crate::engine::ecs::EventSignal::GltfInitialized { gltf, uri }) => {
            Value::Map(HashMap::from([
                (
                    "gltf".to_string(),
                    Value::ComponentObject {
                        id: *gltf,
                        component_type: "GLTF".to_string(),
                    },
                ),
                ("uri".to_string(), Value::String(uri.clone())),
            ]))
        }
        Some(crate::engine::ecs::EventSignal::DataEvent { name, .. }) => {
            Value::String(name.clone())
        }
        Some(crate::engine::ecs::EventSignal::ActorChanged { actor }) => {
            Value::Map(HashMap::from([(
                "actor".into(),
                Value::ComponentObject {
                    id: *actor,
                    component_type: "Actor".into(),
                },
            )]))
        }
        Some(crate::engine::ecs::EventSignal::RoomChanged { graph, from, to }) => {
            let room = |id: ComponentId| Value::ComponentObject {
                id,
                component_type: "Room".into(),
            };
            Value::Map(HashMap::from([
                (
                    "graph".into(),
                    Value::ComponentObject {
                        id: *graph,
                        component_type: "RoomGraph".into(),
                    },
                ),
                ("from".into(), from.map_or(Value::Null, room)),
                ("to".into(), room(*to)),
            ]))
        }
        Some(crate::engine::ecs::EventSignal::RoomLoaded {
            graph,
            room,
            loaded,
        }) => Value::Map(HashMap::from([
            (
                "graph".into(),
                Value::ComponentObject {
                    id: *graph,
                    component_type: "RoomGraph".into(),
                },
            ),
            (
                "room".into(),
                Value::ComponentObject {
                    id: *room,
                    component_type: "Room".into(),
                },
            ),
            ("loaded".into(), Value::Bool(*loaded)),
        ])),
        Some(crate::engine::ecs::EventSignal::CaptureReady { camera }) => {
            Value::Map(HashMap::from([(
                "camera".into(),
                Value::ComponentObject {
                    id: *camera,
                    component_type: "Camera3D".into(),
                },
            )]))
        }
        Some(crate::engine::ecs::EventSignal::ToggleChanged { toggle, value }) => {
            Value::Map(HashMap::from([
                (
                    "toggle".into(),
                    Value::ComponentObject {
                        id: *toggle,
                        component_type: "Toggle".into(),
                    },
                ),
                ("value".into(), Value::Bool(*value)),
            ]))
        }
        Some(crate::engine::ecs::EventSignal::GrabStart {
            pointer,
            raycaster,
            renderable,
            target,
            ray_origin_world,
            ray_dir_world,
        }) => {
            let mut payload = grab_event_payload(*pointer, *target);
            for (key, id, kind) in [
                ("raycaster", *raycaster, "Raycast"),
                ("renderable", *renderable, "Renderable"),
            ] {
                payload.insert(
                    key.into(),
                    Value::ComponentObject {
                        id,
                        component_type: kind.into(),
                    },
                );
            }
            for (key, vector) in [
                ("ray_origin_world", ray_origin_world),
                ("ray_dir_world", ray_dir_world),
            ] {
                payload.insert(
                    key.into(),
                    Value::Array(
                        vector
                            .iter()
                            .map(|value| Value::Number(*value as f64))
                            .collect(),
                    ),
                );
            }
            Value::Map(payload)
        }
        Some(crate::engine::ecs::EventSignal::HoverStart {
            pointer,
            raycaster,
            renderable,
            hit_point,
        }) => {
            let mut payload = hover_event_payload(*pointer, *raycaster, *renderable);
            payload.insert(
                "hit_point".into(),
                Value::Array(hit_point.iter().map(|v| Value::Number(*v as f64)).collect()),
            );
            Value::Map(payload)
        }
        Some(crate::engine::ecs::EventSignal::HoverEnd {
            pointer,
            raycaster,
            renderable,
        }) => Value::Map(hover_event_payload(*pointer, *raycaster, *renderable)),
        Some(crate::engine::ecs::EventSignal::GrabEnd { pointer, target })
        | Some(crate::engine::ecs::EventSignal::PointerGrabbed { pointer, target })
        | Some(crate::engine::ecs::EventSignal::PointerReleased { pointer, target }) => {
            Value::Map(grab_event_payload(*pointer, *target))
        }
        Some(crate::engine::ecs::EventSignal::ProjectileHit {
            zone,
            other_zone,
            point,
            normal,
        }) => {
            let mut payload = HashMap::new();
            for (key, id) in [("zone", *zone), ("other_zone", *other_zone)] {
                payload.insert(
                    key.into(),
                    Value::ComponentObject {
                        id,
                        component_type: "Zone".into(),
                    },
                );
            }
            for (key, vector) in [("point", point), ("normal", normal)] {
                payload.insert(
                    key.into(),
                    Value::Array(vector.iter().map(|v| Value::Number(*v as f64)).collect()),
                );
            }
            Value::Map(payload)
        }
        Some(crate::engine::ecs::EventSignal::ZoneDropped { zone, other_zone, pointer, target }) => {
            let mut payload = grab_event_payload(*pointer, *target);
            let zone_value = |id| Value::ComponentObject { id, component_type: "Zone".into() };
            payload.insert("zone".into(), zone_value(*zone));
            payload.insert("other_zone".into(), other_zone.map_or(Value::Null, zone_value));
            Value::Map(payload)
        }
        Some(crate::engine::ecs::EventSignal::ZoneEntered {
            zone,
            other_zone,
            collidable,
            movement_target,
            movement_target_offset,
        })
        | Some(crate::engine::ecs::EventSignal::ZoneExited {
            zone,
            other_zone,
            collidable,
            movement_target,
            movement_target_offset,
        }) => {
            let mut payload: HashMap<String, Value> = [
                ("zone", *zone, "Zone"),
                ("other_zone", *other_zone, "Zone"),
                ("collidable", *collidable, "Collidable"),
                ("movement_target", *movement_target, "T"),
            ]
            .into_iter()
            .map(|(key, id, kind)| {
                (
                    key.into(),
                    Value::ComponentObject {
                        id,
                        component_type: kind.into(),
                    },
                )
            })
            .collect();
            payload.insert(
                "movement_target_offset".into(),
                Value::Array(
                    movement_target_offset
                        .iter()
                        .map(|v| Value::Number(*v as f64))
                        .collect(),
                ),
            );
            Value::Map(payload)
        }
        Some(crate::engine::ecs::EventSignal::ZoneContact {
            zone,
            collidable,
            velocity,
            other_zone,
            other_collidable,
            point,
            normal,
            fraction,
        }) => {
            let mut payload: HashMap<String, Value> = [
                ("zone", *zone, "Zone"),
                ("collidable", *collidable, "Collidable"),
                ("velocity", *velocity, "Velocity"),
                ("other_zone", *other_zone, "Zone"),
                ("other_collidable", *other_collidable, "Collidable"),
            ]
            .into_iter()
            .map(|(key, id, kind)| {
                (
                    key.into(),
                    Value::ComponentObject {
                        id,
                        component_type: kind.into(),
                    },
                )
            })
            .collect();
            for (key, vector) in [("point", point), ("normal", normal)] {
                payload.insert(
                    key.into(),
                    Value::Array(vector.iter().map(|v| Value::Number(*v as f64)).collect()),
                );
            }
            payload.insert("fraction".into(), Value::Number(*fraction as f64));
            Value::Map(payload)
        }
        Some(crate::engine::ecs::EventSignal::PostureChanged {
            avatar,
            mode,
            previous,
            pose,
            reason,
        }) => {
            let mut payload: HashMap<String, Value> = [
                ("mode", *mode),
                ("previous", *previous),
                ("pose", *pose),
                ("reason", *reason),
            ]
            .into_iter()
            .map(|(key, text)| (key.into(), Value::String(text.into())))
            .collect();
            payload.insert(
                "avatar".into(),
                Value::ComponentObject {
                    id: *avatar,
                    component_type: "AvatarControl".into(),
                },
            );
            Value::Map(payload)
        }
        Some(crate::engine::ecs::EventSignal::MountStarted { rider, mountable })
        | Some(crate::engine::ecs::EventSignal::MountEnded { rider, mountable }) => {
            Value::Map(HashMap::from([
                (
                    "rider".into(),
                    Value::ComponentObject {
                        id: *rider,
                        component_type: "Rider".into(),
                    },
                ),
                (
                    "mountable".into(),
                    Value::ComponentObject {
                        id: *mountable,
                        component_type: "Mountable".into(),
                    },
                ),
            ]))
        }
        Some(crate::engine::ecs::EventSignal::SliderChanged { slider, value })
        | Some(crate::engine::ecs::EventSignal::SliderCommitted { slider, value }) => {
            Value::Map(HashMap::from([
                (
                    "slider".into(),
                    Value::ComponentObject {
                        id: *slider,
                        component_type: "Slider".into(),
                    },
                ),
                ("value".into(), Value::Number(*value as f64)),
            ]))
        }
        Some(crate::engine::ecs::EventSignal::XrButtonDown {
            hand,
            control,
            value,
            ..
        })
        | Some(crate::engine::ecs::EventSignal::XrButtonUp {
            hand,
            control,
            value,
            ..
        })
        | Some(crate::engine::ecs::EventSignal::XrButtonChanged {
            hand,
            control,
            value,
            ..
        }) => Value::Map(HashMap::from([
            ("hand".to_string(), Value::String(format!("{hand:?}"))),
            ("control".to_string(), Value::String(format!("{control:?}"))),
            ("value".to_string(), Value::Number(*value as f64)),
        ])),
        Some(crate::engine::ecs::EventSignal::XrAxisChanged {
            hand,
            control,
            value,
            ..
        }) => Value::Map(HashMap::from([
            ("hand".to_string(), Value::String(format!("{hand:?}"))),
            ("control".to_string(), Value::String(format!("{control:?}"))),
            (
                "value".to_string(),
                Value::Array(vec![
                    Value::Number(value[0] as f64),
                    Value::Number(value[1] as f64),
                ]),
            ),
        ])),
        Some(crate::engine::ecs::EventSignal::XrGamepadLocomotion { active }) => {
            Value::Map(HashMap::from([("active".into(), Value::Bool(*active))]))
        }
        Some(crate::engine::ecs::EventSignal::XrGamepadFlightChanged { flying }) => {
            Value::Map(HashMap::from([("flying".into(), Value::Bool(*flying))]))
        }
        Some(crate::engine::ecs::EventSignal::TextInputChanged { text, caret, .. }) => {
            Value::Map(HashMap::from([
                ("text".to_string(), Value::String(text.clone())),
                ("caret".to_string(), Value::Number(*caret as f64)),
            ]))
        }
        Some(crate::engine::ecs::EventSignal::HttpRequest {
            request_id,
            method,
            path,
            query,
            url,
            headers,
            body_text,
            remote_addr,
        }) => Value::Map(HashMap::from([
            ("request_id".to_string(), Value::Number(*request_id as f64)),
            ("method".to_string(), Value::String(method.clone())),
            ("path".to_string(), Value::String(path.clone())),
            (
                "query".to_string(),
                query
                    .as_ref()
                    .map(|query| Value::String(query.clone()))
                    .unwrap_or(Value::Null),
            ),
            ("url".to_string(), Value::String(url.clone())),
            ("target".to_string(), Value::String(url.clone())),
            ("headers".to_string(), headers_to_value(headers)),
            ("body_text".to_string(), Value::String(body_text.clone())),
            (
                "remote_addr".to_string(),
                remote_addr
                    .as_ref()
                    .map(|addr| Value::String(addr.clone()))
                    .unwrap_or(Value::Null),
            ),
        ])),
        Some(crate::engine::ecs::EventSignal::HttpResponse {
            request_id,
            status,
            ok,
            headers,
            body_text,
            url,
        }) => Value::Map(HashMap::from([
            ("request_id".to_string(), Value::Number(*request_id as f64)),
            ("status".to_string(), Value::Number(*status as f64)),
            ("ok".to_string(), Value::Bool(*ok)),
            ("headers".to_string(), headers_to_value(headers)),
            ("body_text".to_string(), Value::String(body_text.clone())),
            ("url".to_string(), Value::String(url.clone())),
        ])),
        Some(crate::engine::ecs::EventSignal::HttpError {
            request_id,
            phase,
            message,
            url,
            bind_addr,
        }) => Value::Map(HashMap::from([
            (
                "request_id".to_string(),
                request_id
                    .map(|request_id| Value::Number(request_id as f64))
                    .unwrap_or(Value::Null),
            ),
            ("phase".to_string(), Value::String(phase.clone())),
            ("message".to_string(), Value::String(message.clone())),
            (
                "url".to_string(),
                url.as_ref()
                    .map(|url| Value::String(url.clone()))
                    .unwrap_or(Value::Null),
            ),
            (
                "bind_addr".to_string(),
                bind_addr
                    .as_ref()
                    .map(|bind_addr| Value::String(bind_addr.clone()))
                    .unwrap_or(Value::Null),
            ),
        ])),
        Some(crate::engine::ecs::EventSignal::MultiplayerConnected { peer_id, is_host }) => {
            Value::Map(HashMap::from([
                ("peer_id".to_string(), Value::Number(*peer_id as f64)),
                ("is_host".to_string(), Value::Bool(*is_host)),
            ]))
        }
        Some(
            crate::engine::ecs::EventSignal::MultiplayerPeerJoined { peer_id, name }
            | crate::engine::ecs::EventSignal::MultiplayerPeerLeft { peer_id, name },
        ) => Value::Map(HashMap::from([
            ("peer_id".to_string(), Value::Number(*peer_id as f64)),
            ("name".to_string(), Value::String(name.clone())),
        ])),
        Some(crate::engine::ecs::EventSignal::MultiplayerMessage { from, name, text }) => {
            Value::Map(HashMap::from([
                // `from` is an MMS keyword, so the payload key is `sender`.
                ("sender".to_string(), Value::Number(*from as f64)),
                ("name".to_string(), Value::String(name.clone())),
                ("text".to_string(), Value::String(text.clone())),
            ]))
        }
        Some(crate::engine::ecs::EventSignal::MultiplayerError { phase, message }) => {
            Value::Map(HashMap::from([
                ("phase".to_string(), Value::String(phase.clone())),
                ("message".to_string(), Value::String(message.clone())),
            ]))
        }
        Some(crate::engine::ecs::EventSignal::ReplicatedAdded { id, target }) => {
            Value::Map(replicated_event_payload(id, Some(*target)))
        }
        Some(crate::engine::ecs::EventSignal::ReplicatedRemoved { id }) => {
            Value::Map(replicated_event_payload(id, None))
        }
        Some(crate::engine::ecs::EventSignal::ReplicatedMatched {
            id,
            target,
            peer_id,
        }) => {
            let mut payload = replicated_event_payload(id, Some(*target));
            payload.insert("peer_id".into(), Value::Number(*peer_id as f64));
            Value::Map(payload)
        }
        Some(crate::engine::ecs::EventSignal::ReplicatedUnknown { id, peer_id }) => {
            let mut payload = replicated_event_payload(id, None);
            payload.insert("peer_id".into(), Value::Number(*peer_id as f64));
            Value::Map(payload)
        }
        Some(crate::engine::ecs::EventSignal::ReplicatedOwnerChanged {
            id,
            target,
            owner,
            previous,
            is_mine,
        }) => {
            let peer = |id: &Option<u32>| id.map_or(Value::Null, |id| Value::Number(id as f64));
            let mut payload = replicated_event_payload(id, Some(*target));
            payload.insert("owner".into(), peer(owner));
            payload.insert("previous".into(), peer(previous));
            payload.insert("is_mine".into(), Value::Bool(*is_mine));
            Value::Map(payload)
        }
        Some(crate::engine::ecs::EventSignal::XrEyeTrackingUpdated {
            combined_look,
            left_look,
            right_look,
            combined_openness,
        }) => Value::Map(HashMap::from([
            ("combined_look".into(), look_value(*combined_look)),
            ("left_look".into(), look_value(*left_look)),
            ("right_look".into(), look_value(*right_look)),
            (
                "combined_openness".into(),
                combined_openness
                    .map(|v| Value::Number(v as f64))
                    .unwrap_or(Value::Null),
            ),
        ])),
        Some(crate::engine::ecs::EventSignal::XrEyeTrackingHtcUpdated { left, right }) => {
            Value::Map(HashMap::from([
                ("left".into(), htc_eye_value(left)),
                ("right".into(), htc_eye_value(right)),
            ]))
        }
        _ => Value::Null,
    }
}

fn look_value(look: Option<[f32; 3]>) -> Value {
    look.map(|v| Value::Array(v.into_iter().map(|x| Value::Number(x as f64)).collect()))
        .unwrap_or(Value::Null)
}
fn htc_eye_value(eye: &crate::engine::ecs::system::xr_eye_tracking_system::HtcEye) -> Value {
    Value::Map(HashMap::from([
        ("look".into(), look_value(eye.look)),
        (
            "position".into(),
            eye.position
                .map(|v| Value::Array(v.into_iter().map(|x| Value::Number(x as f64)).collect()))
                .unwrap_or(Value::Null),
        ),
        (
            "openness".into(),
            eye.openness
                .map(|v| Value::Number(v as f64))
                .unwrap_or(Value::Null),
        ),
        (
            "wide".into(),
            eye.wide
                .map(|v| Value::Number(v as f64))
                .unwrap_or(Value::Null),
        ),
        (
            "squeeze".into(),
            eye.squeeze
                .map(|v| Value::Number(v as f64))
                .unwrap_or(Value::Null),
        ),
        (
            "pupil_diameter".into(),
            eye.pupil_diameter
                .map(|v| Value::Number(v as f64))
                .unwrap_or(Value::Null),
        ),
    ]))
}

pub(crate) fn source_identity(path: &str) -> Result<mms::SourceId, String> {
    let path = std::path::Path::new(path);
    let resolved = match path.canonicalize() {
        Ok(path) => path,
        Err(_) => {
            let parent = path.parent().unwrap_or_else(|| std::path::Path::new("."));
            let parent = parent.canonicalize().map_err(|error| {
                format!("cannot resolve source path '{}': {error}", path.display())
            })?;
            let file_name = path
                .file_name()
                .ok_or_else(|| format!("source path '{}' has no file name", path.display()))?;
            parent.join(file_name)
        }
    };
    Ok(mms::SourceId::new(resolved.to_string_lossy()))
}

#[cfg(test)]
mod runtime_spec_session_tests {
    use super::*;
    use crate::engine::ecs::component::EmissiveComponent;
    use crate::engine::ecs::{CommandQueue, EventSignal, Signal};

    #[test]
    fn keyboard_payload_has_exactly_code_and_key_fields() {
        let signal = Signal::event(
            ComponentId::default(),
            EventSignal::KeyDown(crate::engine::ecs::KeyboardEvent {
                code: Some("KeyW".to_string()),
                key: "W".to_string(),
            }),
        );
        let Value::Map(payload) = event_arg_value(&signal) else {
            panic!("keyboard callback payload must be a table");
        };
        assert_eq!(payload.len(), 2);
        assert_eq!(
            payload.get("code"),
            Some(&Value::String("KeyW".to_string()))
        );
        assert_eq!(payload.get("key"), Some(&Value::String("W".to_string())));
    }

    #[test]
    fn keyboard_events_example_evaluates_and_registers_all_global_routes() {
        let mut world = World::default();
        let mut rx = RxWorld::default();
        let mut commands = CommandQueue::new();
        let (_session, _intents) = RuntimeSpecSession::start(
            include_str!("../../examples/keyboard-events.mms"),
            &mut world,
            &mut rx,
            None,
            &mut commands,
        )
        .expect("keyboard example should evaluate");
        assert!(rx.has_global_handlers(crate::engine::ecs::SignalKind::KeyDown));
        assert!(rx.has_global_handlers(crate::engine::ecs::SignalKind::KeyPress));
        assert!(rx.has_global_handlers(crate::engine::ecs::SignalKind::KeyUp));
    }

    #[test]
    fn graphics_panel_pause_updates_live_settings_and_syncs_external_changes() {
        use crate::engine::ecs::component::{TextComponent, ToggleComponent};
        let mut scene = crate::engine::Universe::new(World::default());
        scene.load_mms_source_at_path(r#"
            import { graphics_settings_panel } from "../assets/components/panels/graphics_settings_panel.mms"
            GraphicsSettings.secondary_motion.pause(true)
            graphics_settings_panel({root_name="pause_test_panel"})
        "#, "examples/_pause_test.mms").unwrap();
        let named = |world: &World, name| {
            world
                .all_components()
                .find(|&id| world.component_label(id) == Some(name))
                .unwrap()
        };
        let toggle = named(&scene.world, "graphics_secondary_motion_pause_toggle");
        assert!(scene.systems.graphics_settings.secondary_motion_paused());
        assert!(
            scene
                .world
                .get_component_by_id_as::<ToggleComponent>(toggle)
                .unwrap()
                .value()
        );
        scene.systems.rx.push_event(
            toggle,
            EventSignal::ToggleChanged {
                toggle,
                value: false,
            },
        );
        scene.update(0., &Default::default());
        scene.update(0., &Default::default());
        assert!(!scene.systems.graphics_settings.secondary_motion_paused());
        assert!(scene.systems.graphics_settings.secondary_motion_enabled());
        let readout = named(&scene.world, "graphics_secondary_motion_pause_readout");
        assert_eq!(
            scene
                .world
                .get_component_by_id_as::<TextComponent>(readout)
                .unwrap()
                .text,
            "Off"
        );
        scene
            .systems
            .graphics_settings
            .set_secondary_motion_paused(true, &mut scene.command_queue);
        for _ in 0..3 {
            scene.update(0., &Default::default());
        }
        assert!(
            scene
                .world
                .get_component_by_id_as::<ToggleComponent>(toggle)
                .unwrap()
                .value()
        );
        assert_eq!(
            scene
                .world
                .get_component_by_id_as::<TextComponent>(readout)
                .unwrap()
                .text,
            "On"
        );
        scene.systems.graphics_settings.reset();
        assert!(!scene.systems.graphics_settings.secondary_motion_paused());
    }

    #[test]
    fn graphics_settings_preview_and_shared_stage_evaluate_with_strict_runtime() {
        use crate::engine::ecs::component::{
            Camera3DComponent, CameraXRComponent, GLTFComponent, MirrorComponent,
        };

        for (source, path) in [
            (
                include_str!("../../examples/graphics-settings.mms"),
                "examples/graphics-settings.mms",
            ),
            (
                include_str!("../../examples/secondary-motion-desktop.mms"),
                "examples/secondary-motion-desktop.mms",
            ),
        ] {
            let mut world = World::default();
            let mut rx = RxWorld::default();
            let mut assets = RenderAssets::new();
            let mut commands = CommandQueue::new();
            let mut settings = crate::engine::ecs::system::GraphicsSettingsSystem::default();
            let mut intents = Vec::new();
            let host = crate::scripting::host::MittensHost::runtime_lease(
                &mut world,
                &mut rx,
                &mut assets,
                &mut commands,
                &mut intents,
            )
            .with_graphics_settings(&mut settings);
            let _session = RuntimeSpecSession::start_at_path_with_host(source, path, host)
                .unwrap_or_else(|error| panic!("{path}: {error}"));
            for label in [
                "studio_floor",
                "studio_floor_contact",
                "studio_key_light",
                "studio_fill_light",
                "studio_rim_light",
                "pile_a_base_left",
                "pile_a_base_right",
                "pile_a_top",
                "pile_b_base_left",
                "pile_b_base_right",
                "pile_b_top",
                "pile_c_base",
                "pile_c_top",
            ] {
                assert!(
                    world
                        .all_components()
                        .any(|id| world.component_label(id) == Some(label)),
                    "{path}: missing {label}"
                );
            }
            if path == "examples/graphics-settings.mms" {
                assert_eq!(
                    world
                        .all_components()
                        .filter_map(|id| world.get_component_by_id_as::<MirrorComponent>(id))
                        .map(|mirror| mirror.quality)
                        .collect::<Vec<_>>(),
                    [512]
                );
                assert!(!world.all_components().any(|id| {
                    world
                        .get_component_by_id_as::<Camera3DComponent>(id)
                        .is_some()
                }));
                assert!(world.all_components().any(|id| {
                    world
                        .get_component_by_id_as::<CameraXRComponent>(id)
                        .is_some()
                }));
                assert!(
                    world
                        .all_components()
                        .filter_map(|id| world.get_component_by_id_as::<GLTFComponent>(id))
                        .any(|gltf| gltf.uri == "assets/models/mitten.glb")
                );
            }
        }
    }

    #[test]
    fn runtime_spec_session_supports_math_constants_as_properties() {
        let mut world = World::default();
        let mut rx = RxWorld::default();
        let mut commands = CommandQueue::new();
        let source = r#"
            Transform.rotation(0.0, Math.pi, 0.0) { name = "pi-rotation" }
        "#;

        let (_session, _intents) =
            RuntimeSpecSession::start(source, &mut world, &mut rx, None, &mut commands).unwrap();
        assert!(
            world
                .all_components()
                .any(|id| world.component_label(id) == Some("pi-rotation"))
        );
    }

    #[test]
    fn queued_click_callbacks_toggle_emissive_and_retain_table_state() {
        let mut world = World::default();
        let mut rx = RxWorld::default();
        let mut commands = CommandQueue::new();
        let source = r#"
            let glow = Emissive.on() { name = "glow" intensity(3.0) }
            let cube = Transform { name = "cube" glow }
            let state = { a = 0.0 }
            on(cube, "Click", fn(event) {
                if state.a == 0.0 {
                    state.a = 1.0
                    glow.set_intensity(0.15)
                } else {
                    state.a = 0.0
                    glow.set_intensity(3.0)
                }
            })
            cube
        "#;
        let (mut session, _) =
            RuntimeSpecSession::start(source, &mut world, &mut rx, None, &mut commands).unwrap();
        let labelled = |world: &World, label: &str| {
            world
                .all_components()
                .find(|&id| world.component_label(id) == Some(label))
                .unwrap()
        };
        let cube = labelled(&world, "cube");
        let glow = labelled(&world, "glow");
        let click = || {
            Signal::event(
                cube,
                EventSignal::Click {
                    raycaster: ComponentId::default(),
                    renderable: cube,
                    hit_point: [0.0; 3],
                    screen_pos_px: None,
                },
            )
        };

        rx.dispatch_event_handlers(&mut world, &click());
        let output = session.service_callbacks(&mut world, &mut rx, None, &mut commands);
        assert!(output.errors.is_empty(), "{:?}", output.errors);
        assert_eq!(
            world
                .get_component_by_id_as::<EmissiveComponent>(glow)
                .unwrap()
                .intensity,
            0.15
        );

        rx.dispatch_event_handlers(&mut world, &click());
        let output = session.service_callbacks(&mut world, &mut rx, None, &mut commands);
        assert!(output.errors.is_empty(), "{:?}", output.errors);
        assert_eq!(
            world
                .get_component_by_id_as::<EmissiveComponent>(glow)
                .unwrap()
                .intensity,
            3.0
        );
    }

    #[test]
    fn retained_runtime_transform_info_panel_updates_text_on_frame_tick() {
        let mut world = World::default();
        let mut rx = RxWorld::default();
        let mut commands = CommandQueue::new();
        let source = r##"
            import { transform_info_panel } from "../assets/components/ui/transform_info_panel.mms"

            let target = Transform.position(-1.234567, 0.0, 10.5) { name = "telemetry_target" }
            target
            transform_info_panel(target)
        "##;
        let (mut session, output) = RuntimeSpecSession::start_at_path(
            source,
            "examples/_mms_test_transform_info_panel_runtime_spec.mms",
            &mut world,
            &mut rx,
            None,
            &mut commands,
        )
        .unwrap();
        assert!(output.errors.is_empty(), "{:?}", output.errors);

        rx.dispatch_event_handlers(
            &mut world,
            &Signal::event(
                ComponentId::default(),
                EventSignal::FrameTick { dt_sec: 0.1 },
            ),
        );
        let output = session.service_callbacks(&mut world, &mut rx, None, &mut commands);

        assert!(output.errors.is_empty(), "{:?}", output.errors);
        let texts: Vec<_> = output
            .intents
            .into_iter()
            .filter_map(|intent| match intent {
                IntentValue::SetText { text, .. } => Some(text),
                _ => None,
            })
            .collect();
        assert_eq!(texts, ["x: -1.23457", "y: 0.00000", "z: 10.50000"]);
    }

    #[test]
    fn configured_runtime_sessions_are_isolated_and_close_disables_callback_delivery() {
        let configured =
            Arc::new(crate::scripting::runtime_config::build_mittens_runtime().unwrap());
        let source = r#"
            let root = Transform { name = "session-one" }
            on(root, "Click", fn(event) {})
            root
        "#;
        let mut first_world = World::default();
        let mut first_rx = RxWorld::default();
        let mut first_commands = CommandQueue::new();
        let (mut first, output) = RuntimeSpecSession::start_with_runtime(
            configured.clone(),
            source,
            None,
            &mut first_world,
            &mut first_rx,
            None,
            &mut first_commands,
        )
        .unwrap();
        assert!(output.errors.is_empty());

        let mut second_world = World::default();
        let mut second_rx = RxWorld::default();
        let mut second_commands = CommandQueue::new();
        let (mut second, output) = RuntimeSpecSession::start_with_runtime(
            configured,
            "Transform { name = \"session-two\" }",
            None,
            &mut second_world,
            &mut second_rx,
            None,
            &mut second_commands,
        )
        .unwrap();
        assert!(output.errors.is_empty());

        let root = first_world
            .all_components()
            .find(|&id| first_world.component_label(id) == Some("session-one"))
            .unwrap();
        first_rx.dispatch_event_handlers(
            &mut first_world,
            &Signal::event(
                root,
                EventSignal::Click {
                    raycaster: ComponentId::default(),
                    renderable: root,
                    hit_point: [0.0; 3],
                    screen_pos_px: None,
                },
            ),
        );
        let invocation = first.callback_invocations.lock().unwrap().pop().unwrap();
        second.callback_invocations.lock().unwrap().push(invocation);
        let output = second.service_callbacks(
            &mut second_world,
            &mut second_rx,
            None,
            &mut second_commands,
        );
        assert_eq!(output.errors.len(), 1);
        assert!(output.errors[0].contains("belongs to another session"));

        first.close();
        assert!(first.is_closed());
        first_rx.dispatch_event_handlers(
            &mut first_world,
            &Signal::event(
                root,
                EventSignal::Click {
                    raycaster: ComponentId::default(),
                    renderable: root,
                    hit_point: [0.0; 3],
                    screen_pos_px: None,
                },
            ),
        );
        assert!(first.callback_invocations.lock().unwrap().is_empty());
        let output =
            first.service_callbacks(&mut first_world, &mut first_rx, None, &mut first_commands);
        assert_eq!(output.errors, vec!["Mittens RuntimeSpec session is closed"]);
    }
}

#[path = "runtime_callback_delivery.rs"]
mod callback_delivery;

/// The host gate and the evaluator's statement split for one keyframe pass.
fn callback_phases(
    mode: DeferredCallbackMode,
) -> (crate::scripting::host::DeferredCallbackHostPhase, mms::CallbackPhase) {
    use crate::scripting::host::DeferredCallbackHostPhase as Host;
    match mode {
        DeferredCallbackMode::AudioOnly { .. } => (Host::Audio, mms::CallbackPhase::Audio),
        DeferredCallbackMode::VisualOnly => (Host::Visual, mms::CallbackPhase::Visual),
        DeferredCallbackMode::VisualWithAudio => (Host::Visual, mms::CallbackPhase::All),
    }
}

thread_local! {
    /// Tests choose the evaluator per thread (`with_vm`); otherwise `MMS_VM`.
    static VM_OVERRIDE: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

/// Run `f` with the retained sessions it starts on the meowbyte VM (`true`)
/// or the tree walker (`false`).
#[cfg(test)]
pub(crate) fn with_vm<R>(vm: bool, f: impl FnOnce() -> R) -> R {
    let previous = VM_OVERRIDE.with(|cell| cell.replace(Some(vm)));
    let result = f();
    VM_OVERRIDE.with(|cell| cell.set(previous));
    result
}

/// Whether new retained sessions run on the meowbyte VM: `MMS_VM=1` (or any
/// value but `0`), unless a test chose with `with_vm`.
fn uses_vm() -> bool {
    VM_OVERRIDE
        .with(std::cell::Cell::get)
        .unwrap_or_else(|| std::env::var_os("MMS_VM").is_some_and(|value| value != "0"))
}

/// A retained scene session on the evaluator `uses_vm` picks.
fn new_session(
    configured: &crate::scripting::runtime_config::MittensRuntime,
) -> mms::Session<IdleMittensHost> {
    let mut session = configured.runtime().session(IdleMittensHost);
    if uses_vm() {
        static ANNOUNCED: std::sync::Once = std::sync::Once::new();
        ANNOUNCED.call_once(|| eprintln!("[mms] scripts run on the meowbyte VM (MMS_VM)"));
        session.use_vm();
    }
    session
}
