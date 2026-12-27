//! Shared desktop performance mechanisms.
//!
//! - `pacing` schedules redraws and filters pointer motion.
//! - `damage` tracks software frame changes and composites dirty tiles.
//! - `ime` suppresses passive platform input echoes.
//! - `diagnostics` records bounded idle and scroll measurements.
//! - `tooltip` avoids scheduling tooltip work for off-pointer widgets.
//! - `wheel` isolates residual wheel motion across frames and scroll regions.
//!
//! Domain-local caches live with their callers: `PaletteLayout` in
//! `app/palette/ribbon.rs`, `FilterResult` in
//! `app/preferences/shortcuts/filter.rs`, `BatchTreeCache` in
//! `app/batch/view.rs`, and `ZoomWriter` in `app/preferences/zoom_writer.rs`.

pub(crate) mod damage;
pub(crate) mod diagnostics;
pub(crate) mod ime;
pub(crate) mod pacing;
pub(crate) mod tooltip;
pub(crate) mod wheel;

use std::time::Duration;

/// Row count used to group Settings shortcut previews into atlas pages.
pub(crate) const SHORTCUT_ATLAS_PAGE_ROWS: usize = 16;
/// Logical points of Ctrl/Cmd-wheel input required for one discrete step.
pub(crate) const CTRL_WHEEL_POINT_THRESHOLD: f32 = 16.0;

/// Minimum monitor refresh rate accepted for scroll pacing.
const MIN_REFRESH_MILLIHERTZ: u32 = 20_000;
/// Time between monitor refresh queries during scrolling.
const MONITOR_RECHECK_INTERVAL: Duration = Duration::from_secs(1);
/// Squared physical-pixel displacement below which cursor motion is ignored.
const CURSOR_JITTER_SQ_THRESHOLD: f64 = 0.25;
/// Squared physical-pixel distance beyond which a jump to the origin is ignored.
const SYNTHETIC_ORIGIN_DIST_SQ: f64 = 256.0;
