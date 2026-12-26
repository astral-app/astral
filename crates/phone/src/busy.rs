use astral_core::lua::host::{self, hooks};

const BUSY_MS: f64 = 240.0;

/// A phone whose addons are often still running when Discord draws. What it draws for a moment goes without them, the
/// next drawing waits for them again, and so on.
#[derive(Default)]
pub struct Busy {
    is_on: bool,
    until_ms: Option<f64>,
}

impl Busy {
    pub fn set(&mut self, is_on: bool) {
        *self = Self {
            is_on,
            until_ms: None,
        };
    }

    /// Draws, and tells which hooks Discord did not wait for.
    pub fn draw(&mut self, now_ms: f64, draw: impl FnOnce() -> bool) -> Option<String> {
        let is_over = self.until_ms.is_some_and(|until| now_ms >= until);

        if !self.is_on || is_over {
            self.until_ms = None;
            draw();
            return None;
        }

        self.until_ms.get_or_insert(now_ms + BUSY_MS);
        let before = hooks::busy_counts();
        host::pretend_busy(true);
        draw();
        host::pretend_busy(false);
        let skipped: Vec<String> = hooks::busy_counts()
            .into_iter()
            .map(|(hook, count)| (hook, count - before.get(hook).copied().unwrap_or_default()))
            .filter(|(_, count)| *count > 0)
            .map(|(hook, count)| format!("{hook} ×{count}"))
            .collect();

        (!skipped.is_empty()).then(|| {
            format!(
                "Discord drew without addons, as on a busy phone, and draws again shortly. It didn't wait for: {}",
                skipped.join(", ")
            )
        })
    }
}
