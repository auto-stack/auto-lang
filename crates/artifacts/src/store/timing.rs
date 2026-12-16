use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::Write;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

#[derive(Default)]
struct Totals {
    elapsed: Duration,
    stages: BTreeMap<&'static str, (u64, Duration)>,
}

impl Drop for Totals {
    fn drop(&mut self) {
        for (stage, (calls, elapsed)) in &self.stages {
            crate::stages::store_total(stage, *calls, *elapsed);
            if !stderr_enabled() {
                continue;
            }
            let _ = writeln!(
                std::io::stderr().lock(),
                "ACE_STORE pid={} stage={stage} calls={calls} us={}",
                std::process::id(),
                elapsed.as_micros()
            );
        }
    }
}

thread_local! {
    static TOTALS: RefCell<Totals> = RefCell::default();
}

pub(super) struct Timer {
    stage: &'static str,
    start: Instant,
    nested: Duration,
}

fn stderr_enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var("ACE_STORE_TIMINGS").as_deref() == Ok("1"))
}

pub(super) fn measure(stage: &'static str) -> Option<Timer> {
    if !stderr_enabled() && !crate::stages::enabled() {
        return None;
    }
    let nested = TOTALS.try_with(|totals| totals.borrow().elapsed).ok()?;
    Some(Timer {
        stage,
        start: Instant::now(),
        nested,
    })
}

impl Drop for Timer {
    fn drop(&mut self) {
        let elapsed = self.start.elapsed();
        let _ = TOTALS.try_with(|totals| {
            let mut totals = totals.borrow_mut();
            let exclusive = elapsed.saturating_sub(totals.elapsed - self.nested);
            totals.elapsed += exclusive;
            let (calls, time) = totals.stages.entry(self.stage).or_default();
            *calls += 1;
            *time += exclusive;
        });
    }
}
