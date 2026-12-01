//! Test helper: evaluate a scene with live world access on the crate
//! evaluator, as the scene loader does.
//!
//! The session lives as long as the returned [`LiveEval`], so `on(...)` routes
//! stay registered in `rx`. Dispatching a signal only queues its callbacks;
//! [`LiveEval::service`] runs them and returns the intents they produced.

use crate::engine::ecs::{IntentValue, RxWorld, SignalEmitter, World};
use crate::engine::graphics::RenderAssets;
use crate::scripting::runner::{EvalOutput, RuntimeSpecSession};

/// Used when a test has no source file; imports resolve from `examples/`.
const DEFAULT_PATH: &str = "examples/_live_eval_test.mms";

pub(crate) struct LiveEval {
    pub(crate) intents: Vec<IntentValue>,
    pub(crate) errors: Vec<String>,
    pub(crate) session: Option<RuntimeSpecSession>,
}

impl LiveEval {
    /// Run the callbacks queued since the last call.
    pub(crate) fn service(
        &mut self,
        world: &mut World,
        rx: &mut RxWorld,
        emit: &mut dyn SignalEmitter,
    ) -> EvalOutput {
        self.session
            .as_mut()
            .expect("scene failed to evaluate")
            .service_callbacks(world, rx, None, emit)
    }
}

pub(crate) fn live_eval(
    source: &str,
    path: Option<&str>,
    world: &mut World,
    rx: &mut RxWorld,
    assets: Option<&mut RenderAssets>,
    emit: &mut dyn SignalEmitter,
) -> LiveEval {
    let mut graphics = crate::engine::ecs::system::GraphicsSettingsSystem::default();
    let mut xr = crate::engine::ecs::system::XrSettingsSystem::default();
    let mut intents = Vec::new();
    let mut host = crate::scripting::host::MittensHost::new(world, emit, &mut intents)
        .with_rx(rx)
        .with_graphics_settings(&mut graphics)
        .with_xr_settings(&mut xr);
    if let Some(assets) = assets {
        host = host.with_render_assets(assets);
    }
    match RuntimeSpecSession::start_at_path_with_host(source, path.unwrap_or(DEFAULT_PATH), host) {
        Ok(session) => LiveEval {
            intents,
            errors: Vec::new(),
            session: Some(session),
        },
        Err(error) => LiveEval {
            intents,
            errors: vec![error],
            session: None,
        },
    }
}
