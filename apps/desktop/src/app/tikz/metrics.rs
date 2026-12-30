//! Opt-in TikZ work counters and synthetic input for native performance runs.

use crate::{app::App, perf::diagnostics};
use std::time::Instant;

/// Times a single operation when the desktop recorder is enabled.
pub(super) struct Stage {
    label: &'static str,
    start: Instant,
}

impl Stage {
    /// Starts an interval without allocating or reading the clock in normal use.
    pub(super) fn start(label: &'static str) -> Option<Self> {
        diagnostics::enabled().then(|| Self {
            label,
            start: Instant::now(),
        })
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        diagnostics::count(self.label);
        diagnostics::trace(
            self.label,
            self.start.elapsed().as_micros() as u64,
            serde_json::Value::Null,
        );
    }
}

impl App {
    /// Initializes only explicitly requested synthetic desktop benchmark runs.
    pub(in crate::app) fn init_tikz_fixture(&mut self) {
        if !diagnostics::enabled() {
            return;
        }
        let Some(lines @ (100 | 1000 | 5000)) = std::env::var("EQNTIDE_TIKZ_LINES")
            .ok()
            .and_then(|value| value.parse::<usize>().ok())
        else {
            return;
        };
        self.activate_tikz_tab();
        self.tikz.source.code = fixture(lines);
        self.tikz.focus_editor = true;
        self.tikz.mark_clean();
    }

    /// Records numeric state only. Never include source, file names or symbol text.
    pub(super) fn sample_tikz(&self) {
        diagnostics::scroll_sample("tikz-frame", || {
            let preview = self.tikz.preview.as_ref();
            serde_json::json!({
                "length": self.tikz.active_text().len(),
                "popup": self.tikz.completion.open,
                "zoom": self.persisted.tikz_zoom,
                "pan": [self.tikz.preview_pan.x, self.tikz.preview_pan.y],
                "busy": self.tikz.job.is_some(),
                "error": self.tikz.error_log.is_some(),
                "texture": preview.map(|image| image.texture.byte_size()),
                "png": preview.map(|image| image.png.len()),
                "vocab": self.tikz.vocab.extra().commands.len(),
            })
        });
    }
}

/// Builds a compilable, mixed-width figure with an empty input line.
pub(super) fn fixture(lines: usize) -> String {
    let mut code = String::from("\\begin{tikzpicture}\n\n\\draw[thick] (0,0) rectangle (10,6);\n");
    for index in 3..lines - 1 {
        if index % 10 == 0 {
            code.push_str("  \\draw[thick, dashed, line width=1pt] (0,0) -- (1,1); % Tiếng Việt\n");
        } else {
            code.push_str(&format!("% Hình chữ nhật {index}\n"));
        }
    }
    code.push_str("\\end{tikzpicture}");
    code
}
