//! Data Transfer Objects (DTOs) for the local HTTP communication bridge.

use serde::{Deserialize, Serialize};

/// Severity of an add-in dialog notice.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DialogLevel {
    /// Informational notice.
    #[default]
    Info,
    /// Recoverable issue requiring attention.
    Warning,
    /// Operation failure.
    Error,
}

/// Conversion counts displayed with an add-in notice.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct DialogNoticeStats {
    /// Number of equations found.
    pub found: u32,
    /// Number of equations converted.
    pub converted: u32,
    /// Number of equations skipped.
    pub skipped: u32,
}

/// Request payload for authenticated `POST /dialog/notify`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct DialogNotifyRequest {
    /// Add-in host identifier.
    pub source_app: Option<String>,
    /// Client action identifier for correlation.
    pub action_id: Option<String>,
    /// Operation that produced the notice.
    pub operation: Option<String>,
    /// Stable notice identifier, limited to 64 characters.
    pub code: String,
    /// Notice severity, defaulting to informational.
    pub level: DialogLevel,
    /// Optional dialog title, limited to 200 characters.
    pub title: Option<String>,
    /// Main notice text, limited to 4096 characters.
    pub message: String,
    /// Optional diagnostic text, limited to 16384 characters.
    pub detail: Option<String>,
    /// Optional conversion counts.
    pub stats: Option<DialogNoticeStats>,
}

impl DialogNotifyRequest {
    /// Strip terminal escapes and controls, trim whitespace, and bound text lengths.
    pub fn sanitize(mut self) -> Self {
        self.source_app = self
            .source_app
            .map(|value| sanitize_dialog_text(&value, 64, false));
        self.action_id = self
            .action_id
            .map(|value| sanitize_dialog_text(&value, 64, false));
        self.operation = self
            .operation
            .map(|value| sanitize_dialog_text(&value, 64, false));
        self.code = sanitize_dialog_text(&self.code, 64, false);
        self.title = self
            .title
            .map(|value| sanitize_dialog_text(&value, 200, false));
        self.message = sanitize_dialog_text(&self.message, 4096, true);
        self.detail = self
            .detail
            .map(|value| sanitize_dialog_text(&value, 16384, true));
        self
    }
}

/// Response returned by `GET /health`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HealthResponse {
    pub status: String,
    pub version: String,
    pub server: String,
}

/// Response returned by authenticated `GET /host/capabilities`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HostCapabilitiesResponse {
    pub mathtype_ole_installed: bool,
}

/// Request payload for `POST /session/open`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionOpenRequest {
    /// Add-in host identifier, such as "wps_slides" or "powerpoint"; omitted by older clients.
    #[serde(default)]
    pub source_app: Option<String>,
    /// Optional client action identifier correlating requests from one user action.
    #[serde(default)]
    pub action_id: Option<String>,
    /// Optional explicit session operation (`"insert"` or `"edit"`).
    #[serde(default)]
    pub operation: Option<String>,
    /// Raw equation data (Flat OPC XML, OMML `<m:oMath>`, MathML `<math>`, or LaTeX string).
    #[serde(default)]
    pub data: String,
    /// Explicit data format hint ("auto", "flat_opc", "omml", "mathml", "latex").
    #[serde(default = "default_format")]
    pub format: String,
    /// Default target mode for the session ("omml" or "mathtype").
    #[serde(default = "default_target_mode")]
    pub target_mode: String,
    /// Document font size in typographic points (e.g. 12.0, 14.0) at the cursor position.
    #[serde(default)]
    pub font_pt: Option<f32>,
}

/// Response returned by `POST /session/open`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionOpenResponse {
    pub status: String,
    pub session_id: String,
    pub mathml: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub latex: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font_pt: Option<f32>,
}

/// Response returned by `GET /session/:id/wait` upon completion, cancellation, or timeout.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionWaitResponse {
    /// Status: "ready", "cancelled", or "timeout".
    pub status: String,
    pub session_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mathml: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latex: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flat_opc: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub omml: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emf_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub png_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pptx_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width_pt: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height_pt: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub depth_pt: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_pt: Option<f32>,
}

/// Request payload for `POST /session/:id/update`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionUpdateRequest {
    pub mathml: String,
    #[serde(default)]
    pub latex: Option<String>,
    #[serde(default = "default_target_mode")]
    pub target_mode: String,
    #[serde(default = "default_font_pt")]
    pub font_pt: f32,
    #[serde(default)]
    pub action_id: Option<String>,
    #[serde(default)]
    pub source_app: Option<String>,
    #[serde(default)]
    pub operation: Option<String>,
    /// Optional notation override; omitted requests read the active persisted setting.
    #[serde(default)]
    pub symbol_notation: Option<eqntide::SymbolNotation>,
}

/// Generic response for session actions (`update`, `close`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionActionResponse {
    pub status: String,
    pub session_id: String,
}

/// Request payload for `POST /convert/snippet`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConvertSnippetRequest {
    /// Optional client action identifier correlating requests from one user action.
    #[serde(default)]
    pub action_id: Option<String>,
    /// Optional add-in host identifier, such as `"word"` or `"wps_writer"`.
    #[serde(default)]
    pub source_app: Option<String>,
    /// Optional operation label, such as `"toggle_tex"`.
    #[serde(default)]
    pub operation: Option<String>,
    /// Input data string.
    pub data: String,
    /// Source format: "auto", "flat_opc", "flat_opc_omml", "flat_opc_mathtype", "omml", "mathml", "ole_base64", "emf_base64", "wmf_base64".
    #[serde(default = "default_format")]
    pub from: String,
    /// Target format: "flat_opc_omml", "flat_opc_mathtype", "omml", "mathml", "latex", "emf", "png", "picture", "pptx_omml".
    #[serde(default = "default_to_target")]
    pub to: String,
    /// Point size for vector EMF preview rendering.
    #[serde(default = "default_font_pt")]
    pub font_pt: f32,
    /// Optional notation override; omitted requests read the active persisted setting.
    #[serde(default)]
    pub symbol_notation: Option<eqntide::SymbolNotation>,
}

impl Default for ConvertSnippetRequest {
    fn default() -> Self {
        Self {
            action_id: None,
            source_app: None,
            operation: None,
            data: String::new(),
            from: default_format(),
            to: default_to_target(),
            font_pt: default_font_pt(),
            symbol_notation: None,
        }
    }
}

/// Response returned by `POST /convert/snippet`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConvertSnippetResponse {
    pub status: String,
    pub result: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emf_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub png_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pptx_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub omml: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mathml: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latex: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width_pt: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height_pt: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub depth_pt: Option<f32>,
}

/// Single equation item inside a `POST /convert/snippets` batch request.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConvertSnippetBatchItem {
    #[serde(default)]
    pub id: Option<String>,
    pub data: String,
    #[serde(default = "default_format")]
    pub from: String,
    #[serde(default = "default_to_target")]
    pub to: String,
    #[serde(default = "default_font_pt")]
    pub font_pt: f32,
    /// Optional notation override; omitted items read the active persisted setting.
    #[serde(default)]
    pub symbol_notation: Option<eqntide::SymbolNotation>,
}

/// Request payload for `POST /convert/snippets`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConvertSnippetsRequest {
    #[serde(default)]
    pub action_id: Option<String>,
    #[serde(default)]
    pub source_app: Option<String>,
    #[serde(default)]
    pub operation: Option<String>,
    pub items: Vec<ConvertSnippetBatchItem>,
}

/// Aggregate outcome counts for a `POST /convert/snippets` batch.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ConvertSnippetsSummary {
    pub found: usize,
    pub converted: usize,
    pub skipped: usize,
    pub errors: usize,
}

/// Per-item outcome entry returned inside `POST /convert/snippets`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConvertSnippetBatchResult {
    pub id: String,
    pub ok: bool,
    pub status: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emf_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub png_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pptx_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub omml: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mathml: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latex: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width_pt: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height_pt: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub depth_pt: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// Response returned by `POST /convert/snippets`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConvertSnippetsResponse {
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action_id: Option<String>,
    pub summary: ConvertSnippetsSummary,
    pub results: Vec<ConvertSnippetBatchResult>,
}

/// Request payload for `POST /convert/flat-opc-batch`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConvertFlatOpcBatchRequest {
    pub flat_opc: String,
    pub target_kind: String,
    #[serde(default)]
    pub expected_count: Option<usize>,
    #[serde(default)]
    pub action_id: Option<String>,
    #[serde(default)]
    pub source_app: Option<String>,
    #[serde(default)]
    pub operation: Option<String>,
}

/// Per-container outcome entry returned inside `POST /convert/flat-opc-batch`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FlatOpcBatchItem {
    pub is_equation: bool,
    pub ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latex: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// Response returned by `POST /convert/flat-opc-batch`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ConvertFlatOpcBatchResponse {
    pub status: String,
    pub extracted_count: usize,
    pub items: Vec<FlatOpcBatchItem>,
}

/// Request payload for `POST /analyze/latex`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalyzeLatexRequest {
    pub text: String,
    #[serde(default)]
    pub caret_utf16: Option<usize>,
    #[serde(default)]
    pub mode: Option<String>,
    #[serde(default)]
    pub max_match_len: Option<usize>,
}

/// Delimited LaTeX span found in text with exact UTF-16 code-unit bounds.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LatexMatch {
    pub utf16_start: usize,
    pub utf16_end: usize,
    pub raw: String,
    pub latex: String,
    pub delimiter: String,
}

/// Response returned by `POST /analyze/latex`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AnalyzeLatexResponse {
    pub status: String,
    pub matches: Vec<LatexMatch>,
    #[serde(default)]
    pub enclosing_index: Option<usize>,
    pub is_bare_latex: bool,
}

/// Request payload for `POST /diagnostics/client-error`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClientErrorRequest {
    #[serde(default)]
    pub action_id: Option<String>,
    #[serde(default)]
    pub session_id: Option<String>,
    #[serde(default)]
    pub source_app: Option<String>,
    #[serde(default)]
    pub operation: Option<String>,
    pub stage: String,
    pub message: String,
    #[serde(default)]
    pub context_preview: Option<String>,
}

/// Simple status confirmation payload returned by diagnostic and log routes.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StatusResponse {
    pub status: String,
}

/// Error response structure returned on HTTP 4xx/5xx errors.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ErrorResponse {
    pub status: String,
    pub error: String,
}

/// Request payload for `POST /window/show`.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct WindowShowRequest {
    #[serde(default)]
    pub session_id: Option<String>,
    #[serde(default)]
    pub tab: Option<String>,
}

/// Request payload for `POST /target`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TargetRequest {
    /// Output target mode (`"omml"` or `"mathtype"`).
    pub target_mode: String,
}

/// Response payload for `GET /target` and `POST /target`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TargetResponse {
    pub status: String,
    pub target_mode: String,
}

fn default_format() -> String {
    "auto".into()
}

fn default_target_mode() -> String {
    "omml".into()
}

fn default_font_pt() -> f32 {
    12.0
}

fn default_to_target() -> String {
    "omml".into()
}

// Consume complete ANSI CSI, string, and simple escape sequences before filtering text.
fn sanitize_dialog_text(raw: &str, limit: usize, multiline: bool) -> String {
    let mut cleaned = String::new();
    let mut chars = raw.chars().peekable();
    while let Some(character) = chars.next() {
        match character {
            '\x1b' => match chars.peek().copied() {
                Some('[') => {
                    chars.next();
                    skip_dialog_csi(&mut chars);
                }
                Some(']' | 'P' | 'X' | '^' | '_') => {
                    chars.next();
                    skip_dialog_control_string(&mut chars);
                }
                Some(_) => {
                    for escaped in chars.by_ref() {
                        if !(' '..='/').contains(&escaped) {
                            break;
                        }
                    }
                }
                None => {}
            },
            '\u{009b}' => skip_dialog_csi(&mut chars),
            '\u{0090}' | '\u{0098}' | '\u{009d}' | '\u{009e}' | '\u{009f}' => {
                skip_dialog_control_string(&mut chars);
            }
            '\r' if !multiline && chars.peek() != Some(&'\n') => cleaned.push(' '),
            '\n' if !multiline => cleaned.push(' '),
            '\n' | '\t' => cleaned.push(character),
            character if !character.is_control() => cleaned.push(character),
            _ => {}
        }
    }
    cleaned
        .trim()
        .chars()
        .take(limit)
        .collect::<String>()
        .trim()
        .to_owned()
}

fn skip_dialog_csi(chars: &mut impl Iterator<Item = char>) {
    for character in chars.by_ref() {
        if ('@'..='~').contains(&character) {
            break;
        }
    }
}

fn skip_dialog_control_string(chars: &mut std::iter::Peekable<impl Iterator<Item = char>>) {
    while let Some(character) = chars.next() {
        if matches!(character, '\x07' | '\u{009c}') {
            break;
        }
        if character == '\x1b' && chars.peek() == Some(&'\\') {
            chars.next();
            break;
        }
    }
}

#[cfg(test)]
mod dialog_tests;
