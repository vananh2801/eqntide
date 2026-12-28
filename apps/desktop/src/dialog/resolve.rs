//! Canonical, host-aware notice localization with sanitized fallback text.

use crate::i18n::{self, Language, TextKey};
use eqntide_bridge::{DialogLevel, DialogNoticeStats, DialogNotifyRequest};

/// Presentation-ready notice independent of native window state.
pub(super) struct ResolvedDialogNotice {
    pub(super) title: String,
    pub(super) message: String,
    pub(super) level: DialogLevel,
    pub(super) stats: Option<DialogNoticeStats>,
    pub(super) detail: Option<String>,
}

/// Sanitizes even direct callers before resolving canonical messages.
pub(super) fn resolve(request: DialogNotifyRequest, language: Language) -> ResolvedDialogNotice {
    let request = request.sanitize();
    let title_key = severity_key(request.level);
    let slides = matches!(
        request.source_app.as_deref(),
        Some("powerpoint" | "wps_slides")
    );
    let key = match request.code.as_str() {
        "action_busy" => TextKey::AddinDialogActionBusy,
        "no_active_document" => TextKey::AddinDialogNoActiveDocument,
        "no_active_slide" => TextKey::AddinDialogNoActiveSlide,
        "toggle_nothing_found" => {
            if slides {
                TextKey::AddinDialogToggleNothingFoundSlides
            } else {
                TextKey::AddinDialogToggleNothingFoundDocument
            }
        }
        "toggle_partial" => TextKey::AddinDialogTogglePartial,
        "toggle_failed" => TextKey::AddinDialogToggleFailed,
        "toggle_recovery_stopped" => {
            if slides {
                TextKey::AddinDialogToggleRecoveryStoppedSlides
            } else {
                TextKey::AddinDialogToggleRecoveryStoppedDocument
            }
        }
        "toggle_unsupported_formula" => TextKey::AddinDialogToggleUnsupportedFormula,
        "edit_multiple_selected" => {
            if slides {
                TextKey::AddinDialogEditMultipleSelectedSlides
            } else {
                TextKey::AddinDialogEditMultipleSelectedDocument
            }
        }
        "edit_select_single_equation" => {
            if slides {
                TextKey::AddinDialogEditSelectSingleEquationSlides
            } else {
                TextKey::AddinDialogEditSelectSingleEquationDocument
            }
        }
        "edit_invalid_picture_metadata" => TextKey::AddinDialogEditInvalidPictureMetadata,
        "edit_select_single_tikz" => TextKey::AddinDialogEditSelectSingleTikz,
        "omml_unsupported_in_slides" => TextKey::AddinDialogOmmlUnsupportedInSlides,
        "insert_failed" => TextKey::AddinDialogInsertFailed,
        "edit_failed" => TextKey::AddinDialogEditFailed,
        "toggle_error" => TextKey::AddinDialogToggleError,
        "bridge_request_failed" => TextKey::AddinDialogBridgeRequestFailed,
        "bridge_unavailable" => TextKey::AddinDialogBridgeUnavailable,
        "uri_handler_missing" => TextKey::AddinDialogUriHandlerMissing,
        _ => {
            return ResolvedDialogNotice {
                title: request
                    .title
                    .filter(|title| !title.is_empty())
                    .unwrap_or_else(|| i18n::text(language, TextKey::AddinDialogTitle).into()),
                message: request.message,
                level: request.level,
                stats: request.stats,
                detail: request.detail.filter(|detail| !detail.is_empty()),
            }
        }
    };
    let host = match request.source_app.as_deref() {
        Some("powerpoint") => "PowerPoint",
        Some("wps_slides") => "WPS Slides",
        _ => i18n::text(language, TextKey::AddinDialogHostFallback),
    };
    ResolvedDialogNotice {
        title: i18n::text(language, title_key).into(),
        message: i18n::format_text(language, key, &[("host", host)]),
        level: request.level,
        stats: request.stats,
        detail: request.detail.filter(|detail| !detail.is_empty()),
    }
}

/// Returns the localized severity label used in headers.
pub(super) fn severity_key(level: DialogLevel) -> TextKey {
    match level {
        DialogLevel::Info => TextKey::AddinDialogInfo,
        DialogLevel::Warning => TextKey::AddinDialogWarning,
        DialogLevel::Error => TextKey::AddinDialogError,
    }
}
