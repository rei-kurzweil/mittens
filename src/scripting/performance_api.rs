//! `Performance.get_timings_per_frame()`: where the last second's frames
//! spent their time, in milliseconds per frame (src/engine/frame_timings.rs).
//! Calling it turns on GPU timing until 2.5 s after the last call, so
//! `gpu_ms` is null until its timestamps arrive (a frame or two later), once
//! calls stop, and on GPUs without timestamps.
use super::MittensHost;
use crate::scripting::runtime_config::{MittensApi, MittensBinding};
use meow_meow_script as mms;

pub(crate) fn register(builder: &mut mms::RuntimeSpecBuilder<MittensBinding>) {
    builder.namespace("Performance", |namespace| {
        namespace.api(
            "get_timings_per_frame",
            mms::ValueSignature::new(vec![], mms::ValueType::Any),
            MittensBinding::Api(MittensApi::PerformanceTimingsPerFrame),
        );
    });
}

pub(super) fn supports(api: MittensApi) -> bool {
    matches!(api, MittensApi::PerformanceTimingsPerFrame)
}

/// { fps, frame_ms, update_ms, script_ms, systems_ms (update less scripts),
/// prep_ms, record_ms, gpu_ms (or null), views, components, renderables,
/// drawn }.
fn timings_table(t: crate::engine::frame_timings::FrameTimings) -> mms::TransportValue {
    let number = mms::TransportValue::Number;
    mms::TransportValue::Table(vec![
        ("fps".into(), number(t.fps)),
        ("frame_ms".into(), number(t.frame_ms)),
        ("update_ms".into(), number(t.update_ms)),
        ("script_ms".into(), number(t.script_ms)),
        ("systems_ms".into(), number((t.update_ms - t.script_ms).max(0.0))),
        ("prep_ms".into(), number(t.prep_ms)),
        ("record_ms".into(), number(t.record_ms)),
        ("gpu_ms".into(), t.gpu_ms.map_or(mms::TransportValue::Null, number)),
        ("views".into(), number(t.views)),
        ("components".into(), number(t.components as f64)),
        ("renderables".into(), number(t.renderables as f64)),
        ("drawn".into(), number(t.drawn as f64)),
    ])
}

impl MittensHost<'_, '_> {
    pub(super) fn invoke_performance(
        &mut self,
        _api: MittensApi,
        _args: Vec<mms::TransportValue>,
    ) -> Result<mms::HostResponse, mms::HostError> {
        Ok(mms::HostResponse::Transport(timings_table(crate::engine::frame_timings::ask())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timings_table_reports_systems_and_a_null_gpu_until_measured() {
        let table = timings_table(crate::engine::frame_timings::FrameTimings {
            update_ms: 3.0,
            script_ms: 1.0,
            ..Default::default()
        });
        let mms::TransportValue::Table(fields) = table else { panic!("not a table") };
        let field = |name: &str| fields.iter().find(|(key, _)| key == name).map(|(_, v)| v.clone());
        assert_eq!(field("systems_ms"), Some(mms::TransportValue::Number(2.0)));
        assert_eq!(field("gpu_ms"), Some(mms::TransportValue::Null));
    }
}
