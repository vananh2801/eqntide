//! Native Rust desktop application state, frame orchestration, and main window chrome.
//!
//! # Lifecycle & Async Event Flow
//!
//! ```text
//!  main / wgpu_runner / eframe::App
//!        │
//!        ▼
//!  App::new_with_state() ──► runtime::start_bridge() / IPC Instance listener
//!        │
//!        ▼
//!  EventSender<Event> ──► Receiver<Event> (tx / rx)
//!        │                     ▲
//!        ▼                     │ Launch, Window, Bridge, Latex,
//!  App::draw_ui(ui)            │ Session, Finished, Paths, ErrorReportDir, Background*, Batch*, UpdateCheck
//!    ├── process_events() ─────┘
//!    ├── take_save_shortcut() / close guard
//!    ├── sync_render() ──────► eqntide::render::render_interactive_alpha_scaled
//!    ├── draw_shell(ui) ─────► draw_status_bar / draw_sidebar / draw_footer / tab:
//!    │                           ├── draw_editor()       (palette + canvas + latex + keyboard)
//!    │                           ├── draw_batch_tab()    (folder tree / batch worker progress)
//!    │                           ├── draw_settings_tab() (theme, background, startup focus, shortcuts)
//!    │                           └── draw_about_tab()    (version, updates, error reports dir, issue link)
//!    ├── draw_dialogs() / draw_matrix_dialog()
//!    ├── request_latex_parse() ──► debounced background parse -> Event::Latex
//!    └── drain_before_close() / flush_settings()
//! ```

mod about;
mod background;
mod batch;
mod canvas;
mod completion;
mod dialogs;
mod events;
mod gpu;
mod keyboard;
mod navigation;
mod palette;
mod pins;
mod placeholders;
mod preferences;
mod session;
mod shell;
mod state;
mod tikz;
mod zone_nav;
pub(crate) use tikz::{CompileCompletion, TikzVocabUpdate};

#[cfg(test)]
pub(crate) use gpu::font_definitions;
pub(crate) use gpu::{is_software_adapter_name, register_fonts, GpuProfile};
pub(crate) use shell::MIN_WINDOW_SIZE;
pub(in crate::app) use shell::{CONTENT_PADDING, PALETTE_BUTTON_SIZE, PALETTE_GAP, PALETTE_ROWS};
#[cfg(test)]
pub(in crate::app) use shell::{
    PALETTE_HEIGHT, SIDEBAR_BUTTON_HEIGHT, SIDEBAR_CATEGORY_ICON_SIZE, SIDEBAR_COLLAPSED_WIDTH,
    SIDEBAR_WIDTH, STATUS_BAR_HEIGHT,
};

use crate::status::StatusMessage;
use crate::EventSender as Sender;
#[cfg(test)]
use crate::{commands, settings::BackgroundMode, Rendered};
use crate::{
    instance::Instance,
    runtime,
    settings::{self, DocumentTarget, IconStyle, Settings, StartupFocus},
    shortcuts::{ShortcutChord, ShortcutConflict, ShortcutMap},
    theme::ThemeTokens,
    ui::icons::IconCache,
    update::UpdateState,
    Event,
};
use eframe::egui::{self, Rect, Vec2};
pub(super) use eqntide::render::PLACEHOLDER_ATTR;
#[cfg(test)]
use eqntide_bridge::DesktopWindowRequest;
#[cfg(test)]
use eqntide_editor::Caret;
use eqntide_editor::Editor;
use state::{
    BackgroundState, BatchState, CanvasInputState, CanvasRenderState, DocumentState,
    NavigationState, OutputOverrides, PaletteState, PreferencesState, SessionState,
    ShortcutUiState, SourceState, UpdateUiState,
};
#[cfg(test)]
use std::path::PathBuf;
use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::{mpsc::Receiver, Arc},
    time::Instant,
};

/// Fixed height of the bottom LaTeX source panel in DIP.
pub(super) const LATEX_PANEL_HEIGHT: f32 = 88.0;
/// Inner height available to the multiline LaTeX source editor box.
pub(super) const LATEX_INPUT_HEIGHT: f32 = LATEX_PANEL_HEIGHT - CONTENT_PADDING as f32;
/// Fixed equation preview font size in points, independent of output size.
pub(super) const CANVAS_FONT_PT: f32 = 12.0;
/// Settle delay before re-rasterizing the equation texture after a zoom or DPI change.
pub(super) const ZOOM_RERASTER_DELAY: std::time::Duration = std::time::Duration::from_millis(90);

/// Main desktop views.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum AppTab {
    /// Equation editor and palette.
    #[default]
    Editor,
    /// Batch DOCX conversion.
    Batch,
    /// TikZ diagram authoring and preview.
    Tikz,
    /// Application preferences.
    Settings,
    /// Version and update information.
    About,
}

/// Modal form state for inserting a custom `mtable` with chosen dimensions and delimiters.
#[derive(Clone)]
pub(super) struct MatrixDialog {
    /// Number of rows to insert.
    pub(super) rows: usize,
    /// Number of columns to insert.
    pub(super) columns: usize,
    /// Delimiter style for the matrix.
    pub(super) fence: &'static str,
}

impl Default for MatrixDialog {
    fn default() -> Self {
        Self {
            rows: 2,
            columns: 2,
            fence: "parentheses",
        }
    }
}

/// Category filter applied to the customizable palette shortcuts table in Settings.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum ShortcutCategoryFilter {
    /// Show all customizable shortcuts.
    #[default]
    All,
    /// Show only templates with assigned chords.
    AssignedOnly,
    /// Show one palette category.
    Group(&'static str),
}

/// Modal confirmation state when assigning a palette shortcut collides with an existing binding.
#[derive(Clone)]
pub(super) struct ShortcutConflictDialog {
    /// Template that would receive the new chord.
    pub(super) target_source: &'static str,
    /// Chord just entered by the user.
    pub(super) attempted_chord: ShortcutChord,
    /// Existing chord for the target template.
    pub(super) target_previous: Option<ShortcutChord>,
    /// Binding that would be displaced.
    pub(super) conflict: ShortcutConflict,
}

/// Pending window or session transition waiting on unsaved changes or active batch work.
#[derive(Clone, Copy)]
pub(super) enum Intent {
    /// Close the current window.
    Close,
    /// Open the next queued session.
    Next,
}

/// UV bounds and DIP display dimensions for a single icon in [`PaletteAtlas`].
pub(super) struct PaletteAtlasEntry {
    /// Normalized texture UV rectangle inside the sprite sheet.
    pub(super) uv: Rect,
    /// Texture page containing this icon.
    pub(super) texture_id: egui::TextureId,
    /// Logical display size in DIP (normally `40x26`).
    pub(super) display_size: Vec2,
}

/// Current-scale SVG-derived atlas pages for one category or visible shortcut batch.
pub(super) struct PaletteAtlas {
    /// Primary texture handle retained for this atlas working set.
    pub(super) texture: egui::TextureHandle,
    /// Lookup table keyed by canonical `PALETTE` LaTeX template source.
    pub(super) entries: HashMap<&'static str, PaletteAtlasEntry>,
    /// Additional pages retained when the backend texture limit requires splitting.
    pub(super) extra_pages: Vec<egui::TextureHandle>,
    /// Ordered source set and physical icon dimensions used as the cache identity.
    pub(super) sources: Vec<&'static str>,
    /// Rasterized cell dimensions at the effective display scale.
    pub(super) pixel_size: [usize; 2],
    /// Backend texture limit used when packing pages.
    pub(super) max_texture_side: usize,
    /// Icon style (`Math` or `Outline`) rendered into this atlas.
    pub(super) icon_style: IconStyle,
    /// Symbol notation rendered into this atlas.
    pub(super) symbol_notation: eqntide::SymbolNotation,
}

impl PaletteAtlas {
    /// Resolves the common single-page path without per-icon texture switches.
    pub(super) fn texture_id(&self, entry: &PaletteAtlasEntry) -> egui::TextureId {
        if self.extra_pages.is_empty() {
            self.texture.id()
        } else {
            entry.texture_id
        }
    }
}

/// Destination for offline language synchronization.
pub(super) enum UiLanguageSyncTarget {
    /// Platform per-user data directory.
    User,
    /// Explicit temporary data directory for isolated filesystem tests.
    #[cfg(test)]
    Directory(PathBuf),
}

/// Top-level native desktop application state shared across editor, batch, and settings views.
pub struct App {
    /// Drains zoom saves before releasing the instance lock on drop.
    zoom_writer: Option<preferences::ZoomWriter>,
    /// Single-instance lock and IPC listener handle.
    _instance: Option<Instance>,
    /// Sender used by background workers and UI actions to queue [`Event`] messages.
    tx: Sender<Event>,
    /// Receiver drained each frame by `process_events()`.
    rx: Receiver<Event>,
    /// Last applied settings snapshot written to the active settings file when dirty.
    persisted: Settings,
    /// Detected GPU tier controlling animation and raster scaling choices.
    gpu_profile: GpuProfile,
    /// Persistent pinned fragments and active slot navigation.
    pins: pins::Pins,
    /// State for the modal custom matrix dimensions/fence dialog.
    matrix_dialog: Option<MatrixDialog>,
    /// Transient informational or error message displayed in the status bar.
    status: StatusMessage,
    /// Correlated error report recorder for standalone and external-bridge editor failures.
    error_recorder: eqntide::diagnostics::ErrorReportRecorder,
    /// Office bridge, active session and pending transitions.
    office: SessionState,
    /// Equation editor and clean snapshot for dirty tracking.
    document: DocumentState,
    /// LaTeX draft, debounce and source completion.
    source: SourceState,
    /// Transient canvas input, command completion and caret feedback.
    canvas_input: CanvasInputState,
    /// Canvas texture, hit geometry and zoom raster scheduling.
    canvas_render: CanvasRenderState,
    /// Selected view, editor focus, viewport and shared keyboard routing.
    navigation: NavigationState,
    /// Palette atlases and reusable UI icon textures.
    palette: PaletteState,
    /// Manual update checks, downloads and About logo.
    updates: UpdateUiState,
    /// Batch queue, selected options and current job.
    batch: BatchState,
    /// TikZ source, preview and template editing.
    tikz: tikz::TikzState,
    /// Wallpaper textures, import state and cached accent.
    background: BackgroundState,
    /// Settings writeback and language synchronization.
    preferences: PreferencesState,
    /// Shortcut mappings and editor state for shortcut capture.
    shortcut_ui: ShortcutUiState,
}

impl App {
    /// Creates the desktop application from an `eframe` creation context.
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        instance: Instance,
        tx: Sender<Event>,
        rx: Receiver<Event>,
        args: Vec<String>,
    ) -> Self {
        Self::new_with_state(
            &cc.egui_ctx,
            cc.wgpu_render_state.as_ref(),
            false,
            instance,
            tx,
            rx,
            args,
        )
    }

    /// Initializes fonts, GPU profile adaptations, bridge startup, and persisted settings.
    pub(crate) fn new_with_state(
        egui_ctx: &egui::Context,
        wgpu_render_state: Option<&eframe::egui_wgpu::RenderState>,
        is_software_backend: bool,
        instance: Instance,
        tx: Sender<Event>,
        rx: Receiver<Event>,
        args: Vec<String>,
    ) -> Self {
        egui_ctx.set_theme(egui::ThemePreference::System);
        ThemeTokens::apply_style(egui_ctx);
        Self::configure_egui_options(egui_ctx);
        tx.attach(egui_ctx.clone());
        let gpu_profile = gpu::detect_and_apply_gpu_profile(
            egui_ctx,
            wgpu_render_state,
            is_software_backend,
            &args,
        );
        gpu::register_fonts(egui_ctx);
        runtime::start_bridge(tx.clone());
        std::thread::spawn(crate::update::cleanup_updates_dir);
        let mut app = Self::from_parts(Some(instance), tx, rx, args);
        app.gpu_profile = gpu_profile;
        app.background.native_software_background = is_software_backend;
        // Windows known folders ignore per-process APPDATA overrides.
        #[cfg(windows)]
        if crate::perf::diagnostics::enabled()
            && std::env::var_os("EQNTIDE_SCROLL_FIXTURE").is_some()
        {
            let directory = tempfile::tempdir().expect("create isolated benchmark settings");
            app = app.with_settings_in_dir(
                directory.path(),
                eqntide::version::release_version(),
                Some(egui_ctx),
            );
            app.preferences.settings_path = None;
            return app;
        }
        if let Some(config_dir) = eqntide::config::config_dir() {
            app = app.with_settings_in_dir(
                &config_dir,
                eqntide::version::release_version(),
                Some(egui_ctx),
            );
        }
        app.preferences.ui_language_sync_target = Some(UiLanguageSyncTarget::User);
        app.sync_ui_language();
        app.init_tikz_fixture();
        app
    }

    /// Migrates or loads versioned settings in `config_dir` for `version` and applies them.
    pub(crate) fn with_settings_in_dir(
        mut self,
        config_dir: &std::path::Path,
        version: &str,
        egui_ctx: Option<&egui::Context>,
    ) -> Self {
        let (loaded, path) = Settings::load_or_migrate_in_dir(config_dir, version);
        if let Some(directory) = path.parent() {
            self.load_pins(directory);
        }
        self.preferences.settings_path = Some(path);
        self.apply_settings(loaded, egui_ctx);
        self
    }

    /// Resolves a localized desktop string for the active UI language.
    pub(super) fn tr(&self, key: crate::i18n::TextKey) -> &'static str {
        crate::i18n::text(self.persisted.language, key)
    }

    /// Formats a localized desktop string template using named arguments.
    pub(super) fn tr_fmt(&self, key: crate::i18n::TextKey, args: &[(&str, &str)]) -> String {
        crate::i18n::format_text(self.persisted.language, key, args)
    }

    /// Resolves the current status in the active interface language.
    pub(super) fn status_text(&self) -> String {
        self.status.localized(self.persisted.language)
    }

    /// Updates the native viewport window title to match the active UI language.
    pub(super) fn sync_window_title(&self, ctx: &egui::Context) {
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(
            self.tr(crate::i18n::TextKey::StartupWindowTitle).to_owned(),
        ));
    }

    /// Attaches an explicit settings file path and immediately loads and applies any stored preferences.
    #[cfg(test)]
    pub(crate) fn with_settings_path(
        mut self,
        path: PathBuf,
        egui_ctx: Option<&egui::Context>,
    ) -> Self {
        let loaded = Settings::load_from_path(&path);
        if let Some(directory) = path.parent() {
            self.load_pins(directory);
        }
        self.preferences.settings_path = Some(path);
        self.apply_settings(loaded, egui_ctx);
        self
    }

    /// Builds a clean [`App`] state from explicit IPC and event channels without starting I/O.
    pub(super) fn from_parts(
        instance: Option<Instance>,
        tx: Sender<Event>,
        rx: Receiver<Event>,
        args: Vec<String>,
    ) -> Self {
        let editor = Editor::default();
        let math = editor.math();
        let xml = math.to_xml();
        let saved_empty = math.children.is_empty();
        let error_recorder = eqntide::diagnostics::ErrorReportRecorder::new();
        if let Some(inst) = instance.as_ref() {
            error_recorder.register_secret(inst.ipc_secret());
        }
        Self {
            zoom_writer: None,
            _instance: instance,
            tx,
            rx,
            persisted: Settings::default(),
            gpu_profile: GpuProfile::Native,
            pins: pins::Pins::default(),
            matrix_dialog: None,
            status: StatusMessage::default(),
            error_recorder,
            office: SessionState {
                bridge: None,
                bridge_ready: false,
                bridge_status: crate::i18n::TextKey::SessionBridgeConnecting.into(),
                session: None,
                is_tikz: false,
                session_operation: None,
                session_source_app: None,
                loading_session: None,
                queue: VecDeque::new(),
                startup: args,
                busy: false,
                save_clicked: false,
                save_format_menu_open: false,
                pending: None,
                allow_close: false,
                close_deadline: None,
                output_overrides: OutputOverrides::default(),
            },
            tikz: tikz::TikzState::default(),
            document: DocumentState {
                editor,
                saved_xml: xml,
                saved_empty,
                saved_font: 12.0,
                saved_mode: DocumentTarget::default(),
                warning_cache: None,
            },
            source: SourceState {
                latex: String::new(),
                draft_dirty: false,
                latex_generation: 0,
                latex_deadline: None,
                latex_parsing: None,
                latex_error: None,
                source_completion: canvas::SourceCompletionState::default(),
            },
            canvas_input: CanvasInputState {
                ime: String::new(),
                command_error: None,
                command_input: None,
                command_completion: completion::CompletionPopupState::default(),
                latex_groups: vec![],
                expects_latex_group: false,
                caret_blink: None,
                mode_popup: canvas::ModePopupState::default(),
            },
            canvas_render: CanvasRenderState {
                texture: None,
                rendered: None,
                render_key: 1,
                requested_key: 0,
                rendered_raster_scale: None,
                zoom_reraster_deadline: None,
                canvas_wheel: Default::default(),
                last_zoom_poll_pass: None,
            },
            navigation: NavigationState {
                tab: AppTab::default(),
                last_enforced_viewport: None,
                active_editor_focus: StartupFocus::Canvas,
                pending_focus_restore: Some(StartupFocus::Canvas),
                keyboard_handled: false,
                menu_navigation: Default::default(),
                native_ime_state: Default::default(),
                footer_zoom_rect: None,
                zone_nav: Default::default(),
            },
            palette: PaletteState {
                palette_atlas: None,
                previous_palette_atlas: None,
                ui_icons: IconCache::default(),
            },
            updates: UpdateUiState {
                logo_texture: None,
                update_state: UpdateState::Idle,
                update_check_seq: 0,
                update_cancel: Arc::new(std::sync::atomic::AtomicBool::new(false)),
                update_notice: None,
            },
            batch: BatchState {
                file_drag: Default::default(),
                batch_entries: vec![],
                batch_collapsed_dirs: HashSet::new(),
                batch_fixed_font_pt: settings::DEFAULT_FONT_PT,
                batch_details: None,
                batch_run: batch::BatchRun::default(),
            },
            background: BackgroundState {
                applied_accent_seed: None,
                background_texture: None,
                background_load_pending: false,
                background_importing: false,
                background_import_seq: 0,
                background_error: None,
                native_software_background: false,
                software_bg_seq: 0,
                software_bg: None,
            },
            preferences: PreferencesState {
                settings_path: None,
                ui_language_sync_target: None,
                settings_dirty: false,
            },
            shortcut_ui: ShortcutUiState {
                shortcuts: ShortcutMap::default_map(),
                shortcut_capture: None,
                shortcut_capture_error: None,
                shortcut_search: String::new(),
                shortcut_filter: ShortcutCategoryFilter::default(),
                shortcut_conflict: None,
            },
        }
    }

    /// Returns whether a busy operation or modal blocks editor input.
    pub(super) fn has_blocking_modal(&self) -> bool {
        self.office.busy
            || self.office.pending.is_some()
            || self.matrix_dialog.is_some()
            || self.shortcut_ui.shortcut_conflict.is_some()
            || self.batch.batch_details.is_some()
            || self.tikz.template_missing_placeholder_warning
    }

    /// Returns whether the editor tab can accept canvas and palette input.
    pub(super) fn is_editor_interactive(&self) -> bool {
        self.navigation.tab == AppTab::Editor
            && !self.source.draft_dirty
            && !self.office.is_tikz
            && !self.has_blocking_modal()
    }

    /// Prepares wheel input for the active editor and any popup or discrete control.
    pub(crate) fn prepare_wheel_input(&self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        let horizontal_guard = self
            .is_editor_interactive()
            .then_some(self.persisted.category.as_str());
        crate::perf::wheel::prepare_input(ctx, raw, horizontal_guard);
    }

    /// Executes one full desktop frame: drains events, guards window close, paints the UI, and flushes state.
    pub(crate) fn draw_ui(&mut self, ui: &mut egui::Ui) {
        if ui.ctx().current_pass_index() == 0 {
            self.process_events(ui.ctx());
        }
        self.draw_frame(ui);
    }

    fn draw_frame(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let started = crate::perf::diagnostics::enabled().then(Instant::now);
        crate::perf::diagnostics::count("ui-pass");
        if crate::perf::diagnostics::enabled() {
            crate::perf::diagnostics::state(serde_json::json!({
                "category": self.persisted.category,
                "palette": crate::perf::wheel::horizontal_wheel_diagnostics(&ctx),
                "pass_nr": ctx.cumulative_pass_nr(),
                "source": self.source.latex,
                "render_busy": false,
                "render_key": self.canvas_render.render_key,
                "requested_key": self.canvas_render.requested_key,
                "draft_dirty": self.source.draft_dirty,
                "focused": ctx.input(|input| input.focused),
                "pixels_per_point": ctx.pixels_per_point(),
                "zoom": self.persisted.zoom,
                "footer_zoom_rect": self.navigation.footer_zoom_rect,
                "tex_size": self.canvas_render.texture.as_ref().map(|texture| texture.size()),
                "viewport": ctx.input(|input| [input.viewport_rect().width(), input.viewport_rect().height()]),
            }));
        }
        Self::configure_egui_options(&ctx);
        self.enforce_window_minimum_if_needed(&ctx);
        self.batch.file_drag.sync_native(&ctx);
        if self.navigation.tab != AppTab::Settings
            || self.office.pending.is_some()
            || self.office.busy
        {
            self.shortcut_ui.shortcut_capture = None;
            self.shortcut_ui.shortcut_capture_error = None;
        }
        self.suppress_text_edit_readline_chords(&ctx);
        let save_requested = if self.shortcut_ui.shortcut_capture.is_some()
            || self.shortcut_ui.shortcut_conflict.is_some()
        {
            false
        } else {
            Self::take_save_shortcut(&ctx)
        };
        let preview_requested = self.navigation.tab == AppTab::Tikz
            && !self.has_blocking_modal()
            && ctx.input_mut(|input| input.consume_key(egui::Modifiers::CTRL, egui::Key::Enter));
        if self.navigation.tab == AppTab::Tikz && (preview_requested || save_requested) {
            self.dismiss_tikz_completion();
        }
        if ctx.input(|input| input.viewport().close_requested()) && !self.office.allow_close {
            self.cancel_tikz_split_drag(&ctx);
            self.tikz.template_draft = None;
            self.tikz.template_missing_placeholder_warning = false;
            self.tikz.cancel_compile();
            if !self.is_dirty()
                && self.office.session.is_none()
                && self.office.queue.is_empty()
                && !self.batch.batch_run.running
                && !self.office.busy
            {
                self.flush_settings();
                self.office.allow_close = true;
            } else {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.office.pending = Some(Intent::Close);
            }
        }
        // Refresh changed geometry before navigation. A zoom-only refresh can wait
        // until draw_shell has applied keyboard edits to this same frame.
        if self.canvas_render.requested_key != self.canvas_render.render_key {
            self.sync_render(&ctx);
        }
        ui.add_enabled_ui(!self.has_pin_removal_confirmation(), |ui| {
            self.draw_shell(ui)
        });
        if self.navigation.tab != AppTab::Editor
            || !ctx.memory(|mem| mem.has_focus(Self::editor_focus_id(StartupFocus::Canvas)))
        {
            self.canvas_input.ime.clear();
        }
        if self.navigation.tab != AppTab::Batch {
            self.batch.file_drag.take_paths(None, false);
        }
        if (preview_requested || self.tikz.preview_clicked)
            && self.navigation.tab == AppTab::Tikz
            && !self.office.allow_close
            && !self.has_pin_removal_confirmation()
        {
            self.start_tikz_preview();
        }
        if !self.has_pin_removal_confirmation()
            && self.navigation.tab == AppTab::Tikz
            && save_requested
            && self.is_tikz_template_input_focused(&ctx)
        {
            self.save_tikz_template_draft(&ctx);
        } else if !self.has_pin_removal_confirmation()
            && self.navigation.tab == AppTab::Tikz
            && (save_requested || std::mem::take(&mut self.tikz.save_clicked))
            && self.can_save()
        {
            self.save_tikz();
        } else if !self.has_pin_removal_confirmation()
            && self.navigation.tab != AppTab::Tikz
            && !self.office.is_tikz
            && (save_requested || self.office.save_clicked)
            && self.can_save()
        {
            self.save_equation();
        }
        let had_template_warning = self.tikz.template_missing_placeholder_warning;
        self.draw_tikz_template_warning_modal(&ctx);
        if had_template_warning && !self.tikz.template_missing_placeholder_warning {
            self.advance_session_queue(&ctx);
        }
        self.draw_batch_details(&ctx);
        self.draw_matrix_dialog(&ctx);
        self.draw_shortcut_conflict_dialog(&ctx);
        self.sync_render(&ctx);
        self.draw_dialogs(&ctx);
        self.draw_pin_removal_dialog(&ctx);
        if self.navigation.tab != AppTab::Tikz
            || self.has_blocking_modal()
            || self.office.allow_close
        {
            self.cancel_tikz_split_drag(&ctx);
        }
        if self.navigation.tab != AppTab::Tikz
            || self.has_blocking_modal()
            || self.tikz.save_menu_open
        {
            self.reset_tikz_completion();
        }
        self.request_latex_parse(&ctx);
        self.drain_before_close(&ctx);
        if self.preferences.settings_dirty && !ctx.input(|input| input.pointer.any_down()) {
            self.flush_settings();
        }
        if let Some(started) = started {
            crate::perf::diagnostics::trace(
                "ui-work",
                started.elapsed().as_micros() as u64,
                serde_json::Value::Null,
            );
        }
    }
}

impl eframe::App for App {
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        for event in &mut raw_input.events {
            if matches!(event, egui::Event::MouseWheel { .. }) {
                crate::perf::diagnostics::count("delivered-wheel");
            }
            if let egui::Event::Paste(text) = event {
                if text.contains(['\r', '\u{000b}']) {
                    *text = eqntide::latex::normalize_source_lines(text);
                }
            }
        }
        self.prepare_wheel_input(ctx, raw_input);
    }

    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.process_background(ctx);
    }

    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        ThemeTokens::for_mode(visuals.dark_mode)
            .app_bg
            .to_normalized_gamma_f32()
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw_frame(ui);
        let ctx = ui.ctx();
        let pixels_per_point = ctx.pixels_per_point();
        let ime = ctx.output(|output| output.ime);
        self.navigation
            .native_ime_state
            .prepare(ctx, ime.as_ref(), pixels_per_point);
    }
}

#[cfg(test)]
mod tests;
