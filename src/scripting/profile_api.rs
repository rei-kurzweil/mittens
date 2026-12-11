//! MMS section timing: `Profile.begin(label)` / `Profile.end(label)` around
//! script work (AI decisions, network syncing), accumulating each label's
//! calls, total and worst time, printed once a second as `[Profile]` lines,
//! largest total first. Off unless `MITTENS_PROFILE=1`: then each call only
//! checks a flag and returns, so instrumented scripts cost one host call per
//! mark until the marks are taken out. Nested sections are timed
//! separately (an outer section includes its inner ones). The last window
//! is also kept as one line (`last_report`) for performance recordings.
use super::MittensHost;
use crate::scripting::runtime_config::{MittensApi, MittensBinding};
use meow_meow_script as mms;
use std::cell::RefCell;
use std::collections::HashMap;
use std::time::{Duration, Instant};

pub(crate) fn register(builder: &mut mms::RuntimeSpecBuilder<MittensBinding>) {
    builder.namespace("Profile", |namespace| {
        namespace.api(
            "begin",
            mms::ValueSignature::new(vec![mms::ValueType::String], mms::ValueType::Null),
            MittensBinding::Api(MittensApi::ProfileBegin),
        );
        namespace.api(
            "end",
            mms::ValueSignature::new(vec![mms::ValueType::String], mms::ValueType::Null),
            MittensBinding::Api(MittensApi::ProfileEnd),
        );
        namespace.api(
            "enabled",
            mms::ValueSignature::new(vec![], mms::ValueType::Bool),
            MittensBinding::Api(MittensApi::ProfileEnabled),
        );
    });
}

pub(super) fn supports(api: MittensApi) -> bool {
    matches!(api, MittensApi::ProfileBegin | MittensApi::ProfileEnd | MittensApi::ProfileEnabled)
}

fn enabled() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var("MITTENS_PROFILE").is_ok_and(|v| v == "1"))
}

#[derive(Default)]
struct Section {
    calls: u64,
    total: Duration,
    worst: Duration,
}

#[derive(Default)]
struct Sections {
    open: HashMap<String, Instant>,
    done: HashMap<String, Section>,
    since: Option<Instant>,
}

thread_local! {
    static SECTIONS: RefCell<Sections> = RefCell::new(Sections::default());
    static LAST: RefCell<String> = const { RefCell::new(String::new()) };
}

/// The last second's sections as "label ms/s xcalls worst, ...", largest
/// total first (empty until a window has closed, or with profiling off).
pub(crate) fn last_report() -> String {
    LAST.with_borrow(|last| last.clone())
}

impl Sections {
    fn begin(&mut self, label: &str) {
        self.open.insert(label.to_string(), Instant::now());
    }

    fn end(&mut self, label: &str) {
        let Some(started) = self.open.remove(label) else {
            return;
        };
        let elapsed = started.elapsed();
        let section = self.done.entry(label.to_string()).or_default();
        section.calls += 1;
        section.total += elapsed;
        section.worst = section.worst.max(elapsed);
        let since = *self.since.get_or_insert_with(Instant::now);
        if since.elapsed() >= Duration::from_secs(1) {
            self.report(since.elapsed());
        }
    }

    /// The last window's sections, largest total first, then a fresh window.
    fn report(&mut self, window: Duration) {
        let mut rows: Vec<_> = self.done.drain().collect();
        rows.sort_by(|a, b| b.1.total.cmp(&a.1.total));
        let seconds = window.as_secs_f64().max(1e-6);
        let mut line = Vec::with_capacity(rows.len());
        for (label, section) in rows {
            line.push(format!(
                "{label} {:.3} x{} worst {:.3}",
                section.total.as_secs_f64() * 1000.0 / seconds,
                section.calls,
                section.worst.as_secs_f64() * 1000.0
            ));
            eprintln!(
                "[Profile] {label}: {:.3} ms/s over {} calls (worst {:.3} ms)",
                section.total.as_secs_f64() * 1000.0 / seconds,
                section.calls,
                section.worst.as_secs_f64() * 1000.0
            );
        }
        LAST.with_borrow_mut(|last| *last = line.join(", "));
        self.since = Some(Instant::now());
    }
}

impl MittensHost<'_, '_> {
    pub(super) fn invoke_profile(
        &mut self,
        api: MittensApi,
        args: Vec<mms::TransportValue>,
    ) -> Result<mms::HostResponse, mms::HostError> {
        if api == MittensApi::ProfileEnabled {
            return Ok(mms::HostResponse::Transport(mms::TransportValue::Bool(enabled())));
        }
        if !enabled() {
            return Ok(mms::HostResponse::Unit);
        }
        let [mms::TransportValue::String(label)] = args.as_slice() else {
            return Err(mms::HostError::failure("Profile", "expects one string label"));
        };
        SECTIONS.with_borrow_mut(|sections| {
            if api == MittensApi::ProfileBegin {
                sections.begin(label);
            } else {
                sections.end(label);
            }
        });
        Ok(mms::HostResponse::Unit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sections_count_and_time_each_label_and_ignore_unmatched_ends() {
        let mut sections = Sections::default();
        sections.end("never began");
        assert!(sections.done.is_empty());
        for _ in 0..3 {
            sections.begin("raiders.retarget");
            sections.end("raiders.retarget");
        }
        let section = &sections.done["raiders.retarget"];
        assert_eq!(section.calls, 3);
        assert!(section.worst <= section.total);
    }
}
