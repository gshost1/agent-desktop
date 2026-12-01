use crate::{Deadline, wait::deadline::now};
use std::{io::Write, sync::OnceLock, time::Instant};

pub struct EngineTiming(Option<(&'static str, Instant, Instant)>);

impl EngineTiming {
    pub fn start(phase: &'static str, deadline: Deadline) -> Self {
        Self::until(phase, deadline.expires_at())
    }

    pub fn until(phase: &'static str, deadline: Instant) -> Self {
        static ENABLED: OnceLock<bool> = OnceLock::new();
        let enabled = *ENABLED.get_or_init(|| {
            std::env::var_os("DESKREF_ENGINE_TIMING").is_some_and(|value| value == "1")
        });
        Self(enabled.then(|| (phase, now(), deadline)))
    }
}

impl Drop for EngineTiming {
    fn drop(&mut self) {
        if let Some((phase, start, deadline)) = self.0 {
            let end = now();
            let elapsed = end.saturating_duration_since(start).as_millis();
            let remaining = deadline.saturating_duration_since(end).as_millis();
            let _ = writeln!(
                std::io::stderr().lock(),
                "deskref_engine_timing phase={phase} elapsed_ms={elapsed} remaining_ms={remaining}"
            );
        }
    }
}
