use std::{
    fmt::Write as _,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use anyhow::Error;

pub(crate) struct StepTimer {
    stage: &'static str,
    started_at: Instant,
}

impl StepTimer {
    pub(crate) fn start(stage: &'static str, detail: impl AsRef<str>) -> Self {
        log_event(stage, format!("begin: {}", detail.as_ref()));
        Self {
            stage,
            started_at: Instant::now(),
        }
    }

    pub(crate) fn ok(self, detail: impl AsRef<str>) {
        log_event(
            self.stage,
            format!(
                "ok in {}: {}",
                format_duration(self.started_at.elapsed()),
                detail.as_ref()
            ),
        );
    }

    pub(crate) fn skip(self, detail: impl AsRef<str>) {
        log_event(
            self.stage,
            format!(
                "skip in {}: {}",
                format_duration(self.started_at.elapsed()),
                detail.as_ref()
            ),
        );
    }

    pub(crate) fn fail(self, error: &Error) {
        log_event(
            self.stage,
            format!(
                "failed in {}: {}",
                format_duration(self.started_at.elapsed()),
                format_error_chain(error)
            ),
        );
    }
}

pub(crate) fn log_event(stage: &str, message: impl AsRef<str>) {
    eprintln!(
        "[jvmsense3 ts={}.{:03} stage={}] {}",
        unix_timestamp_seconds(),
        unix_timestamp_millis_part(),
        stage,
        message.as_ref()
    );
}

pub(crate) fn format_error_chain(error: &Error) -> String {
    let mut message = String::new();

    for (index, cause) in error.chain().enumerate() {
        if index > 0 {
            message.push_str(" | caused by: ");
        }
        let _ = write!(&mut message, "{cause}");
    }

    message
}

fn format_duration(duration: Duration) -> String {
    if duration.as_secs() > 0 {
        format!("{:.3}s", duration.as_secs_f64())
    } else {
        format!("{}ms", duration.as_millis())
    }
}

fn unix_timestamp_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn unix_timestamp_millis_part() -> u32 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .subsec_millis()
}
