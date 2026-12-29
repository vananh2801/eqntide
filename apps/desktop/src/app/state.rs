//! Subsystem state shared by the desktop frame and feature modules.

use super::{
    batch, canvas, completion, keyboard, zone_nav, AppTab, Intent, PaletteAtlas,
    ShortcutCategoryFilter, ShortcutConflictDialog, UiLanguageSyncTarget,
};
use crate::status::StatusMessage;
use crate::{
    commands,
    settings::{DocumentTarget, StartupFocus},
    shortcuts::ShortcutMap,
    ui::icons::IconCache,
    update::UpdateState,
    Rendered,
};
use eframe::egui::{self, Vec2};
use eqntide_bridge::{DesktopWindowRequest, ServerHandle};
use eqntide_editor::{Caret, Editor};
use std::{
    collections::{HashSet, VecDeque},
    path::PathBuf,
    sync::Arc,
    time::Instant,
};

/// Per-document output supplied by a launch request or Office session.
#[derive(Default)]
pub(super) struct OutputOverrides {
    /// Font size provided by the originating document.
    pub(super) font_pt: Option<f32>,
    /// Export format provided by the originating document.
    pub(super) target: Option<DocumentTarget>,
}

/// Office bridge, active session and pending transitions.
pub(super) struct SessionState {
    /// Hosted HTTP bridge handle when desktop owns port `17890`.
    pub(super) bridge: Option<ServerHandle>,
    /// Whether the Office bridge is reachable (hosted or external).
    pub(super) bridge_ready: bool,
    /// Human-readable bridge status shown in the status-bar indicator tooltip.
    pub(super) bridge_status: StatusMessage,
    /// Active Office editing session ID, if opened from Word/PowerPoint.
    pub(super) session: Option<String>,
    /// Whether the active session edits a TikZ diagram.
    pub(super) is_tikz: bool,
    /// Operation slug (`"insert"` or `"edit"`) for the active Office session.
    pub(super) session_operation: Option<String>,
    /// Office host application (`"word"`, `"powerpoint"`, `"wps_writer"`, etc.) for the active session.
    pub(super) session_source_app: Option<String>,
    /// Session ID currently being fetched in the background.
    pub(super) loading_session: Option<String>,
    /// Pending window/session requests waiting behind an active or dirty equation.
    pub(super) queue: VecDeque<DesktopWindowRequest>,
    /// Launch arguments buffered before `bridge_ready` becomes true.
    pub(super) startup: Vec<String>,
    /// True while a session fetch, save/cancel post, or close drain is in flight.
    pub(super) busy: bool,
    /// Set by clicking Save; processed after widgets update in `draw_ui()`.
    pub(super) save_clicked: bool,
    /// Whether the standalone footer's format selector is open.
    pub(super) save_format_menu_open: bool,
    /// Pending transition (`Close` or `Next`) awaiting unsaved-changes confirmation.
    pub(super) pending: Option<Intent>,
    /// Set once clean/drained so the viewport may close without prompting again.
    pub(super) allow_close: bool,
    /// Deadline bounding how long close waits for pending bridge long-polls.
    pub(super) close_deadline: Option<Instant>,
    /// Output values supplied by a document or Office host.
    pub(super) output_overrides: OutputOverrides,
}

/// Equation editor and clean snapshot for dirty tracking.
pub(super) struct DocumentState {
    /// Structural MathML equation editor state and undo/redo history.
    pub(super) editor: Editor,
    /// Clean MathML XML baseline used for dirty detection.
    pub(super) saved_xml: String,
    /// True when the clean baseline equation started empty (`Edit` vs `Insert`).
    pub(super) saved_empty: bool,
    /// Clean font size (pt) baseline used for dirty detection.
    pub(super) saved_font: f32,
    /// Clean export target baseline.
    pub(super) saved_mode: DocumentTarget,
    /// Cached compatibility warning `(render_key, latex_gen, target, message)`.
    pub(super) warning_cache: Option<(u64, u64, DocumentTarget, Option<String>)>,
}

/// LaTeX draft, debounce and source completion.
pub(super) struct SourceState {
    /// Live LaTeX source buffer synchronized with `editor`.
    pub(super) latex: String,
    /// True while `latex` has unparsed user edits not yet reflected in `editor`.
    pub(super) draft_dirty: bool,
    /// Monotonic counter invalidating stale background LaTeX parse responses.
    pub(super) latex_generation: u64,
    /// Debounce deadline after typing in the LaTeX box before spawning a parse.
    pub(super) latex_deadline: Option<Instant>,
    /// Generation currently being parsed by a background thread.
    pub(super) latex_parsing: Option<u64>,
    /// Validation/parse error from the LaTeX source editor.
    pub(super) latex_error: Option<String>,
    /// State for caret-anchored LaTeX autocomplete in the bottom source box.
    pub(super) source_completion: canvas::SourceCompletionState,
}

/// Transient canvas input, command completion and caret feedback.
pub(super) struct CanvasInputState {
    /// Active IME preedit composition string on the equation canvas.
    pub(super) ime: String,
    /// Validation/parse error from the canvas inline `\command` popup.
    pub(super) command_error: Option<String>,
    /// State for the inline canvas `\command` autocomplete popup when open.
    pub(super) command_input: Option<commands::Input>,
    /// Cached suggestions and shortcut tracking for the canvas command buffer.
    pub(super) command_completion: completion::CompletionPopupState,
    /// Stack of open `{...}` placeholder scopes tracked during fast canvas typing.
    pub(super) latex_groups: Vec<u64>,
    /// True right after inserting a template whose next `{` should scope its slot.
    pub(super) expects_latex_group: bool,
    /// Blink timer state `(caret, revision, cmd_len, phase_start)`.
    pub(super) caret_blink: Option<(Caret, u64, usize, f64)>,
    /// Transient Text/Math feedback and mode observation baseline.
    pub(super) mode_popup: canvas::ModePopupState,
}

/// Canvas texture, hit geometry and zoom raster scheduling.
pub(super) struct CanvasRenderState {
    /// Uploaded alpha-mask texture for the current equation preview.
    pub(super) texture: Option<egui::TextureHandle>,
    /// Latest interactive preview hit regions and placeholder bounding boxes.
    pub(super) rendered: Option<Rendered>,
    /// Monotonic revision bumped whenever the equation or font size changes.
    pub(super) render_key: u64,
    /// Last `render_key` submitted to the renderer.
    pub(super) requested_key: u64,
    /// Target physical raster scale used by the currently uploaded equation texture.
    pub(super) rendered_raster_scale: Option<f32>,
    /// Debounce deadline before re-rasterizing at an updated zoom or DPI.
    pub(super) zoom_reraster_deadline: Option<Instant>,
    /// Previous hit area and zoom for same-frame footer layout.
    pub(super) canvas_wheel: canvas::CanvasWheel,
    /// Last `egui` pass number in which `poll_zoom_reraster` ran from `sync_render`.
    pub(super) last_zoom_poll_pass: Option<u64>,
}

/// Selected view, editor focus, viewport and shared keyboard routing.
pub(super) struct NavigationState {
    /// Active main view.
    pub(super) tab: AppTab,
    /// Last enforced `(viewport_size, fullscreen_or_max)` to avoid redundant commands.
    pub(super) last_enforced_viewport: Option<(Vec2, bool)>,
    /// Most recently focused editor surface (`Canvas` or `Latex`) for focus restore.
    pub(super) active_editor_focus: StartupFocus,
    /// One-shot focus restoration request consumed on the next editor frame.
    pub(super) pending_focus_restore: Option<StartupFocus>,
    /// Prevents running `handle_canvas_keyboard()` twice between `draw_shell()` and `draw_canvas()`.
    pub(super) keyboard_handled: bool,
    /// Shared held-arrow timing and menu input ownership.
    pub(super) menu_navigation: keyboard::MenuNavigation,
    /// Last IME output consumed by the eframe integration.
    pub(super) native_ime_state: crate::perf::ime::ImeState,
    /// Last painted footer zoom widget rectangle for native benchmark diagnostics.
    pub(super) footer_zoom_rect: Option<[f32; 4]>,
    /// Two-layer keyboard zone navigation state across all tabs.
    pub(super) zone_nav: zone_nav::ZoneNavState,
}

/// Palette atlases and reusable UI icon textures.
pub(super) struct PaletteState {
    /// Active SVG-derived category or visible shortcut atlas at the current display scale.
    pub(super) palette_atlas: Option<PaletteAtlas>,
    /// Previous SVG atlas working set; at most two sets are retained.
    pub(super) previous_palette_atlas: Option<PaletteAtlas>,
    /// Current-scale Tabler SVG textures shared across foreground colors.
    pub(super) ui_icons: IconCache,
}

/// Manual update checks, downloads and About logo.
pub(super) struct UpdateUiState {
    /// Cached application logo texture for the About view.
    pub(super) logo_texture: Option<egui::TextureHandle>,
    /// Current state of the manual About-tab GitHub Release update check.
    pub(super) update_state: UpdateState,
    /// Monotonic sequence ID discarding stale background update check responses.
    pub(super) update_check_seq: u64,
    /// Cancellation flag shared with the active update download worker.
    pub(super) update_cancel: Arc<std::sync::atomic::AtomicBool>,
    /// Inline status note shown under `UpdateState::Available` (e.g., `"Update cancelled."`).
    pub(super) update_notice: Option<String>,
}

/// Batch queue, selected options and current job.
pub(super) struct BatchState {
    /// Transient native file offers and pending accepted transfers.
    pub(super) file_drag: crate::file_drop::FileDrag,
    /// Queued `.docx` files and folder items in the Batch tab.
    pub(super) batch_entries: Vec<crate::batch::BatchEntry>,
    /// Set of collapsed directory keys in the batch tree.
    pub(super) batch_collapsed_dirs: HashSet<String>,
    /// Last fixed size retained when switching to Auto.
    pub(super) batch_fixed_font_pt: f32,
    /// Open row details and return-focus target.
    pub(super) batch_details: Option<(usize, egui::Id)>,
    /// Captured options and live progress of the current batch run.
    pub(super) batch_run: batch::BatchRun,
}

/// Wallpaper textures, import state and cached accent.
pub(super) struct BackgroundState {
    /// Last accent seed synced into `egui::Context` global styles.
    pub(super) applied_accent_seed: Option<[u8; 3]>,
    /// GPU texture handle for the custom app background image.
    pub(super) background_texture: Option<egui::TextureHandle>,
    /// Deferred load flag so startup disk image decoding runs on first UI frame.
    pub(super) background_load_pending: bool,
    /// True while importing/resizing a user-chosen background image off-thread.
    pub(super) background_importing: bool,
    /// Sequence ID discarding superseded background image imports.
    pub(super) background_import_seq: u64,
    /// Last error from loading or importing a custom background image.
    pub(super) background_error: Option<StatusMessage>,
    /// True when running with the software backbuffer painter instead of wgpu/glow.
    pub(super) native_software_background: bool,
    /// Monotonic revision for invalidating software-painter cached background bitmaps.
    pub(super) software_bg_seq: u64,
    /// Shared CPU bitmap passed to [`crate::software_painter::SoftwarePainter`].
    pub(super) software_bg: Option<Arc<crate::software_painter::SoftwareBackgroundImage>>,
}

/// Settings writeback and language synchronization.
pub(super) struct PreferencesState {
    /// Resolved on-disk path to the active versioned settings file (None in isolated unit tests).
    pub(super) settings_path: Option<PathBuf>,
    /// Optional language synchronization target; absent in isolated constructors.
    pub(super) ui_language_sync_target: Option<UiLanguageSyncTarget>,
    /// True when `persisted` has unsaved changes waiting for flush.
    pub(super) settings_dirty: bool,
}

/// Shortcut mappings and editor state for shortcut capture.
pub(super) struct ShortcutUiState {
    /// Resolved bidirectional table of customizable palette shortcuts.
    pub(super) shortcuts: ShortcutMap,
    /// Canonical `PALETTE` source currently recording a new shortcut in Settings, if any.
    pub(super) shortcut_capture: Option<&'static str>,
    /// Inline validation hint shown when an invalid key is pressed during shortcut capture.
    pub(super) shortcut_capture_error: Option<String>,
    /// Search query filtering the customizable palette shortcuts list in Settings.
    pub(super) shortcut_search: String,
    /// Active category/assignment filter for the customizable palette shortcuts list.
    pub(super) shortcut_filter: ShortcutCategoryFilter,
    /// Open shortcut conflict-resolution modal state, if any.
    pub(super) shortcut_conflict: Option<ShortcutConflictDialog>,
}
