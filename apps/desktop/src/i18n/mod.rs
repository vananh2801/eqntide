//! Compile-time locale catalogs and single-pass named text formatting.

// These APIs are consumed by the subsequent desktop UI localization pass.
#[allow(dead_code)]
mod generated {
    include!(concat!(env!("OUT_DIR"), "/i18n_gen.rs"));
}

pub(crate) use generated::{Language, TextKey};

/// Resolve a desktop string, falling back to English for omitted translations.
pub(crate) fn text(lang: Language, key: TextKey) -> &'static str {
    generated::lookup_text(lang, key)
}

/// Substitute named arguments once, preserving unknown tokens and literal braces.
pub(crate) fn format_text(lang: Language, key: TextKey, args: &[(&str, &str)]) -> String {
    substitute(text(lang, key), args)
}

/// Resolve a palette category name or retain the supplied fallback.
pub(crate) fn palette_group_label<'a>(
    lang: Language,
    group_id: &str,
    fallback: &'a str,
) -> &'a str {
    generated::lookup_palette_group(lang, group_id).unwrap_or(fallback)
}

/// Resolve a canonical palette item name or retain the canonical label.
pub(crate) fn palette_item_label(lang: Language, canonical_label: &str) -> &str {
    generated::lookup_palette_label(lang, canonical_label).unwrap_or(canonical_label)
}

fn substitute(template: &str, args: &[(&str, &str)]) -> String {
    let mut output = String::with_capacity(template.len());
    let mut copied_until = 0;
    let mut token_start = None;
    for (offset, character) in template.char_indices() {
        match character {
            '{' => token_start = Some(offset + 1),
            '}' => {
                if let Some(start) = token_start.take() {
                    let name = &template[start..offset];
                    if !name.is_empty() {
                        if let Some((_, replacement)) =
                            args.iter().find(|(argument, _)| *argument == name)
                        {
                            output.push_str(&template[copied_until..start - 1]);
                            output.push_str(replacement);
                            copied_until = offset + 1;
                        }
                    }
                }
            }
            character if character.is_ascii_alphanumeric() || character == '_' => {}
            _ => token_start = None,
        }
    }
    output.push_str(&template[copied_until..]);
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn languages_round_trip_and_follow_manifest() {
        assert_eq!(Language::default(), Language::En);
        assert!(Language::ALL.contains(&Language::En));
        assert!(Language::ALL.contains(&Language::Vi));
        assert!(Language::ALL.contains(&Language::Ru));
        let mut codes = std::collections::BTreeSet::new();
        for &language in Language::ALL {
            assert!(codes.insert(language.code()));
            assert!(!language.native_name().trim().is_empty());
            assert_eq!(Language::from_code(language.code()), Some(language));
            assert_eq!(
                Language::from_code(&format!(" {} ", language.code().to_uppercase())),
                Some(language)
            );
            let serialized = serde_json::to_string(&language).unwrap();
            assert_eq!(serialized, format!("\"{}\"", language.code()));
            assert_eq!(
                serde_json::from_str::<Language>(&serialized).unwrap(),
                language
            );
        }
        for invalid in ["", "unknown", "English", "en-US"] {
            assert_eq!(Language::from_code(invalid), None);
            assert!(serde_json::from_value::<Language>(serde_json::json!(invalid)).is_err());
        }
    }

    #[test]
    fn registered_languages_cover_every_key() {
        assert!(!generated::ALL_TEXT_KEYS.is_empty());
        for &(name, key) in generated::ALL_TEXT_KEYS {
            for &language in Language::ALL {
                assert!(
                    generated::has_translation(language, key),
                    "{}: {name}",
                    language.code()
                );
                assert!(
                    !text(language, key).trim().is_empty(),
                    "{}: {name}",
                    language.code()
                );
            }
        }
    }

    #[test]
    fn tikz_template_tooltip_includes_shortcut_in_every_locale() {
        for &language in Language::ALL {
            assert!(
                text(language, TextKey::TikzTemplateTooltip).contains("(Alt+T)"),
                "missing Template shortcut for {}",
                language.code()
            );
        }
    }

    #[test]
    fn formatting_is_named_and_never_cascades() {
        assert_eq!(
            format_text(
                Language::En,
                TextKey::PinsRemoveConfirm,
                &[("slot", "{other}"), ("other", "wrong")]
            ),
            "Remove pinned formula {other}?"
        );
        assert_eq!(
            substitute("{name} {name} {missing} {", &[("name", "Tiếng Việt")]),
            "Tiếng Việt Tiếng Việt {missing} {"
        );
        assert_eq!(
            substitute("{\\{name} ...}", &[("name", "textstyle")]),
            "{\\textstyle ...}"
        );
        assert_eq!(
            substitute("{first}/{second}", &[("second", "2"), ("first", "1")]),
            "1/2"
        );
        assert_eq!(
            palette_group_label(Language::Vi, "missing-group", "Fallback"),
            "Fallback"
        );
        assert_eq!(
            palette_item_label(Language::Vi, "missing item"),
            "missing item"
        );
    }

    #[test]
    fn registered_languages_cover_every_palette_group_and_catalog_label() {
        for group in crate::palette::UI_GROUPS {
            assert_eq!(
                generated::lookup_palette_group(Language::En, group.id),
                Some(group.label),
                "missing or mismatched en UI group: {}",
                group.id
            );
            for &language in Language::ALL {
                if language == Language::En {
                    continue;
                }
                let localized =
                    generated::lookup_palette_group(language, group.id).unwrap_or_else(|| {
                        panic!("missing {} UI group: {}", language.code(), group.id)
                    });
                assert!(!localized.trim().is_empty());
                assert_ne!(
                    localized,
                    group.label,
                    "untranslated {} group: {}",
                    language.code(),
                    group.id
                );
            }
        }
        for &(group_id, label) in eqntide::catalog::GROUPS {
            assert_eq!(
                generated::lookup_palette_group(Language::En, group_id),
                Some(label),
                "missing or mismatched en catalog group: {group_id}"
            );
            for &language in Language::ALL {
                let localized =
                    generated::lookup_palette_group(language, group_id).unwrap_or_else(|| {
                        panic!("missing {} catalog group: {group_id}", language.code())
                    });
                assert!(!localized.trim().is_empty());
            }
        }
        for entry in eqntide::catalog::ENTRIES {
            assert_eq!(
                generated::lookup_palette_label(Language::En, entry.label),
                Some(entry.label),
                "missing en catalog entry label: {}",
                entry.label
            );
            for &language in Language::ALL {
                let localized = generated::lookup_palette_label(language, entry.label)
                    .unwrap_or_else(|| {
                        panic!(
                            "missing {} catalog entry label: {}",
                            language.code(),
                            entry.label
                        )
                    });
                assert!(!localized.trim().is_empty());
            }
        }
        for symbol in eqntide::catalog::SYMBOLS {
            assert_eq!(
                generated::lookup_palette_label(Language::En, symbol.label),
                Some(symbol.label),
                "missing en catalog symbol label: {}",
                symbol.label
            );
            for &language in Language::ALL {
                let localized = generated::lookup_palette_label(language, symbol.label)
                    .unwrap_or_else(|| {
                        panic!(
                            "missing {} catalog symbol label: {}",
                            language.code(),
                            symbol.label
                        )
                    });
                assert!(!localized.trim().is_empty());
            }
        }
        // SI symbols are language-independent. Translate textual modifiers and command labels.
        let labels = eqntide::catalog::COMMANDS
            .iter()
            .map(|entry| entry.1)
            .chain(
                eqntide::catalog::UNIT_COMMANDS
                    .iter()
                    .filter_map(|&(name, label, _)| {
                        matches!(name, "per" | "squared" | "cubed").then_some(label)
                    }),
            );
        for label in labels {
            assert_eq!(
                generated::lookup_palette_label(Language::En, label),
                Some(label),
                "missing en command label: {label}"
            );
            for &language in Language::ALL {
                let localized =
                    generated::lookup_palette_label(language, label).unwrap_or_else(|| {
                        panic!("missing {} command label: {label}", language.code())
                    });
                assert!(!localized.trim().is_empty());
            }
        }
    }
}
