//! `Performance.get_timings_per_frame()`: where the last second's frames
//! spent their time, in milliseconds per frame (src/engine/frame_timings.rs).
//! Calling it turns on GPU timing until 2.5 s after the last call, so
//! `gpu_ms` is null until its timestamps arrive (a frame or two later), once
//! calls stop, and on GPUs without timestamps.
//!
//! `Performance.save_benchmark(snapshots)`: writes an array of snapshot
//! tables (numbers, strings, null) to `benchmarks/perf-<UTC time>.mms` as an
//! MMS module (`export let snapshots = [...]`) and returns its path. The host
//! names the file; scripts only supply the data.
//!
//! `Performance.mark(text)`: notes a moment (a playtest's button press, a
//! wave coming out) for whoever is recording; `Performance.take_marks()`
//! returns the texts since the last call, oldest first, and forgets them. A
//! recorder takes them with each snapshot, so they sit beside the timings of
//! their second. Nobody recording: only the latest MAX_MARKS are kept.
//!
//! `Performance.now_seconds()`: the scene clock at the start of this frame, in
//! seconds from an arbitrary start. Subtract two to see how long ago
//! something was, with nothing running in between.
//!
//! `Performance.request_draw_census()`: at the end of the next frame's render
//! preparation, a one-off count of its draw calls and instances by phase, by
//! shape and material, and by owner, written to `benchmarks/draws-<unix
//! time>.mms` (src/engine/graphics/draw_census.rs; the path is logged).
use super::MittensHost;
use crate::scripting::runtime_config::{MittensApi, MittensBinding};
use meow_meow_script as mms;
use std::cell::RefCell;
use std::collections::VecDeque;

pub(crate) fn register(builder: &mut mms::RuntimeSpecBuilder<MittensBinding>) {
    builder.namespace("Performance", |namespace| {
        namespace.api(
            "get_timings_per_frame",
            mms::ValueSignature::new(vec![], mms::ValueType::Any),
            MittensBinding::Api(MittensApi::PerformanceTimingsPerFrame),
        );
        namespace.api(
            "request_draw_census",
            mms::ValueSignature::new(vec![], mms::ValueType::Null),
            MittensBinding::Api(MittensApi::PerformanceRequestDrawCensus),
        );
        namespace.api(
            "mark",
            mms::ValueSignature::new(vec![mms::ValueType::String], mms::ValueType::Null),
            MittensBinding::Api(MittensApi::PerformanceMark),
        );
        namespace.api(
            "take_marks",
            mms::ValueSignature::new(vec![], mms::ValueType::Array),
            MittensBinding::Api(MittensApi::PerformanceTakeMarks),
        );
        namespace.api(
            "now_seconds",
            mms::ValueSignature::new(vec![], mms::ValueType::F64),
            MittensBinding::Api(MittensApi::PerformanceNowSeconds),
        );
        namespace.api(
            "save_benchmark",
            mms::ValueSignature::new(vec![mms::ValueType::Array], mms::ValueType::String),
            MittensBinding::Api(MittensApi::PerformanceSaveBenchmark),
        );
    });
}

pub(super) fn supports(api: MittensApi) -> bool {
    matches!(
        api,
        MittensApi::PerformanceTimingsPerFrame
            | MittensApi::PerformanceSaveBenchmark
            | MittensApi::PerformanceRequestDrawCensus
            | MittensApi::PerformanceMark
            | MittensApi::PerformanceTakeMarks
            | MittensApi::PerformanceNowSeconds
    )
}

/// { fps, frame_ms, worst_frame_ms, update_ms, script_ms, systems_ms (update less scripts),
/// prep_ms, record_ms, wait_ms (blocked on the XR runtime), gpu_ms (or null), views, components, renderables,
/// drawn, lights, drawn_lights, skinned, drawn_skinned, skins_updated and
/// joints_updated (per frame), systems ([{ name, ms }]: the frame's six
/// most expensive phases, most first), systems_top (the same as one string,
/// "name ms, ...", for recordings), signals (dispatched per frame),
/// signals_top ("kind count ms, ...": the signal kinds taking the most time,
/// count and ms per frame), zone_sensors, zone_movers, zone_pairs and
/// zone_overlaps (zone observation per frame), physics_steps (per frame),
/// step_bodies, step_resting and step_moved (per physics step: enabled
/// bodies, grounded and still ones, moved ones), xr_ms and window_ms (each
/// output's whole render, record and wait included), gpu_done_ms and
/// end_frame_ms (inside xr_ms: blocked until the GPU finished the views, and
/// the runtime's end of frame), display_lead_ms (from reading a frame's head
/// and hand poses to its predicted display time, or null), overlapped (share
/// of frames whose GPU work ran on into the next update), between_ms (the frame
/// left over: event loop and anything outside update, prep and the
/// renders), raycasts (Physics.raycast calls per frame), tree_rebuilds,
/// tree_patches and tree_nodes (transform tree upkeep per frame: full
/// rebuilds, per-root patches, components walked), phases (every
/// phase over 0.05 ms, "name ms, ...", most first) and profile (the
/// last second's Profile sections, "label ms/s xcalls worst ms, ...";
/// empty unless MITTENS_PROFILE=1) }.
fn timings_table(t: crate::engine::frame_timings::FrameTimings) -> mms::TransportValue {
    let number = mms::TransportValue::Number;
    let top = t.top_phases(6);
    let phases = t
        .top_phases(crate::engine::update_phases::COUNT)
        .iter()
        .filter(|(_, ms)| *ms >= 0.05)
        .map(|(name, ms)| format!("{name} {ms:.2}"))
        .collect::<Vec<_>>()
        .join(", ");
    mms::TransportValue::Table(vec![
        ("fps".into(), number(t.fps)),
        ("frame_ms".into(), number(t.frame_ms)),
        ("worst_frame_ms".into(), number(t.worst_frame_ms)),
        ("update_ms".into(), number(t.update_ms)),
        ("script_ms".into(), number(t.script_ms)),
        ("systems_ms".into(), number((t.update_ms - t.script_ms).max(0.0))),
        ("prep_ms".into(), number(t.prep_ms)),
        ("record_ms".into(), number(t.record_ms)),
        ("wait_ms".into(), number(t.wait_ms)),
        ("gpu_ms".into(), t.gpu_ms.map_or(mms::TransportValue::Null, number)),
        ("views".into(), number(t.views)),
        ("components".into(), number(t.components as f64)),
        ("renderables".into(), number(t.renderables as f64)),
        ("drawn".into(), number(t.drawn as f64)),
        ("lights".into(), number(t.lights as f64)),
        ("drawn_lights".into(), number(t.drawn_lights as f64)),
        ("skinned".into(), number(t.skinned as f64)),
        ("drawn_skinned".into(), number(t.drawn_skinned as f64)),
        ("skins_updated".into(), number(t.skins_updated)),
        ("joints_updated".into(), number(t.joints_updated)),
        ("systems".into(), mms::TransportValue::Array(top.iter().map(|(name, ms)| mms::TransportValue::Table(vec![
            ("name".into(), mms::TransportValue::String((*name).into())),
            ("ms".into(), number(*ms)),
        ])).collect())),
        ("systems_top".into(), mms::TransportValue::String(
            top.iter().map(|(name, ms)| format!("{name} {ms:.2}")).collect::<Vec<_>>().join(", "),
        )),
        ("signals".into(), number(t.signals)),
        ("signals_top".into(), mms::TransportValue::String(
            t.signals_top
                .iter()
                .flatten()
                .map(|share| format!("{} {:.1} {:.2}", share.key.name(), share.per_frame, share.ms))
                .collect::<Vec<_>>()
                .join(", "),
        )),
        ("zone_sensors".into(), number(t.zone_sensors)),
        ("zone_movers".into(), number(t.zone_movers)),
        ("zone_pairs".into(), number(t.zone_pairs)),
        ("zone_overlaps".into(), number(t.zone_overlaps)),
        ("physics_steps".into(), number(t.physics_steps)),
        ("step_bodies".into(), number(t.step_bodies)),
        ("step_resting".into(), number(t.step_resting)),
        ("step_moved".into(), number(t.step_moved)),
        ("xr_ms".into(), number(t.xr_ms)),
        ("gpu_done_ms".into(), number(t.gpu_done_ms)),
        ("end_frame_ms".into(), number(t.end_frame_ms)),
        ("display_lead_ms".into(), t.display_lead_ms.map_or(mms::TransportValue::Null, number)),
        ("overlapped".into(), number(t.overlapped)),
        ("window_ms".into(), number(t.window_ms)),
        ("between_ms".into(), number(t.between_ms)),
        ("raycasts".into(), number(t.raycasts)),
        ("tree_rebuilds".into(), number(t.tree_rebuilds)),
        ("tree_patches".into(), number(t.tree_patches)),
        ("tree_nodes".into(), number(t.tree_nodes)),
        ("phases".into(), mms::TransportValue::String(phases)),
        ("profile".into(), mms::TransportValue::String(super::profile_api::last_report())),
    ])
}

const MAX_MARKS: usize = 64;

thread_local! {
    static MARKS: RefCell<VecDeque<String>> = const { RefCell::new(VecDeque::new()) };
}

fn mark(text: &str) {
    MARKS.with_borrow_mut(|marks| {
        if marks.len() == MAX_MARKS {
            marks.pop_front();
        }
        marks.push_back(text.to_string());
    });
}

fn take_marks() -> Vec<String> {
    MARKS.with_borrow_mut(|marks| marks.drain(..).collect())
}

const BENCHMARK_DIR: &str = "benchmarks";
const MAX_SNAPSHOTS: usize = 100_000;

/// A number with at most two decimals, trailing zeros dropped.
fn mms_number(value: f64) -> String {
    if !value.is_finite() {
        return "null".into();
    }
    let text = format!("{value:.2}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" { "0".into() } else { text.into() }
}

fn mms_value(value: &mms::TransportValue) -> Option<String> {
    use mms::TransportValue as V;
    Some(match value {
        V::Null => "null".into(),
        V::Bool(b) => b.to_string(),
        V::Number(n) => mms_number(*n),
        V::String(s) => format!("{s:?}"),
        _ => return None,
    })
}

/// Snapshot tables as an MMS module, one snapshot a line.
fn benchmark_module(snapshots: &[mms::TransportValue], saved_at: &str) -> Result<String, String> {
    use std::fmt::Write;
    let mut text = String::new();
    let _ = writeln!(text, "// Performance recording saved {saved_at}: {} snapshots from", snapshots.len());
    let _ = writeln!(text, "// Performance.get_timings_per_frame(), times in ms per frame.");
    let _ = writeln!(text, "export let saved_at = {saved_at:?}");
    text.push_str("export let snapshots = [\n");
    for (index, snapshot) in snapshots.iter().enumerate() {
        let mms::TransportValue::Table(fields) = snapshot else {
            return Err(format!("snapshot {index} is not a table"));
        };
        text.push_str("    {");
        // "second" first, the rest by name, so lines read the same way.
        let mut fields: Vec<_> = fields.iter().collect();
        fields.sort_by_key(|(key, _)| (key != "second", key.clone()));
        for (key, value) in fields {
            if key.is_empty() || !key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                return Err(format!("snapshot {index}: field name {key:?} is not an identifier"));
            }
            let value = mms_value(value)
                .ok_or_else(|| format!("snapshot {index}: {key} must be a number, string, bool or null"))?;
            let _ = write!(text, " {key} = {value}");
        }
        text.push_str(" },\n");
    }
    text.push_str("]\n");
    Ok(text)
}

/// UTC civil time from Unix seconds (Howard Hinnant's days-to-civil).
fn utc_parts(unix: u64) -> (i64, u32, u32, u32, u32, u32) {
    let days = (unix / 86_400) as i64;
    let secs = (unix % 86_400) as u32;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day, secs / 3600, secs / 60 % 60, secs % 60)
}

fn save_benchmark(args: &[mms::TransportValue]) -> Result<String, mms::HostError> {
    const OPERATION: &str = "Performance.save_benchmark";
    let [mms::TransportValue::Array(snapshots)] = args else {
        return Err(mms::HostError::failure(OPERATION, "expects one array of snapshot tables"));
    };
    if snapshots.len() > MAX_SNAPSHOTS {
        return Err(mms::HostError::failure(OPERATION, format!("more than {MAX_SNAPSHOTS} snapshots")));
    }
    let unix = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let (y, mo, d, h, mi, s) = utc_parts(unix);
    let saved_at = format!("{y:04}-{mo:02}-{d:02} {h:02}:{mi:02}:{s:02} UTC");
    let text = benchmark_module(snapshots, &saved_at).map_err(|e| mms::HostError::failure(OPERATION, e))?;
    std::fs::create_dir_all(BENCHMARK_DIR)
        .map_err(|e| mms::HostError::failure(OPERATION, format!("cannot create {BENCHMARK_DIR}: {e}")))?;
    let stem = format!("{BENCHMARK_DIR}/perf-{y:04}-{mo:02}-{d:02}_{h:02}-{mi:02}-{s:02}");
    let mut path = format!("{stem}.mms");
    let mut n = 2;
    while std::path::Path::new(&path).exists() {
        path = format!("{stem}-{n}.mms");
        n += 1;
    }
    std::fs::write(&path, text)
        .map_err(|e| mms::HostError::failure(OPERATION, format!("cannot write {path}: {e}")))?;
    Ok(path)
}

impl MittensHost<'_, '_> {
    pub(super) fn invoke_performance(
        &mut self,
        api: MittensApi,
        args: Vec<mms::TransportValue>,
    ) -> Result<mms::HostResponse, mms::HostError> {
        if api == MittensApi::PerformanceRequestDrawCensus {
            crate::engine::graphics::draw_census::request();
            return Ok(mms::HostResponse::Unit);
        }
        if api == MittensApi::PerformanceNowSeconds {
            let now = crate::engine::ecs::system::clock_system::frame_time_sec();
            return Ok(mms::HostResponse::Transport(mms::TransportValue::Number(now)));
        }
        if api == MittensApi::PerformanceMark {
            let [mms::TransportValue::String(text)] = args.as_slice() else {
                return Err(mms::HostError::failure("Performance.mark", "expects one string"));
            };
            mark(text);
            return Ok(mms::HostResponse::Unit);
        }
        if api == MittensApi::PerformanceTakeMarks {
            let marks = take_marks().into_iter().map(mms::TransportValue::String).collect();
            return Ok(mms::HostResponse::Transport(mms::TransportValue::Array(marks)));
        }
        if api == MittensApi::PerformanceSaveBenchmark {
            let path = save_benchmark(&args)?;
            return Ok(mms::HostResponse::Transport(mms::TransportValue::String(path)));
        }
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

    #[test]
    fn snapshots_become_one_mms_table_a_line() {
        use mms::TransportValue as V;
        let snapshot = V::Table(vec![
            ("second".into(), V::Number(3.0)),
            ("gpu_ms".into(), V::Null),
            ("script_ms".into(), V::Number(12.345)),
        ]);
        let text = benchmark_module(&[snapshot], "2026-12-04 21:03:11 UTC").unwrap();
        assert!(text.contains("export let snapshots = [\n    { second = 3 gpu_ms = null script_ms = 12.35 },\n]\n"), "{text}");
        assert!(benchmark_module(&[V::Number(1.0)], "x").is_err());
    }

    #[test]
    fn marks_are_taken_once_in_order_and_only_the_latest_are_kept() {
        take_marks();
        mark("a");
        mark("b");
        assert_eq!(take_marks(), ["a", "b"]);
        assert!(take_marks().is_empty());
        for i in 0..MAX_MARKS + 2 {
            mark(&i.to_string());
        }
        let marks = take_marks();
        assert_eq!(marks.len(), MAX_MARKS);
        assert_eq!(marks[0], "2");
    }

    #[test]
    fn unix_seconds_become_a_utc_date() {
        assert_eq!(utc_parts(0), (1970, 1, 1, 0, 0, 0));
        // 2026-12-04 21:03:11 UTC
        assert_eq!(utc_parts(1_796_418_191), (2026, 12, 4, 21, 3, 11));
    }
}
