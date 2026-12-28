//! Generates validated locale catalogs and configures native platform resources.
#![forbid(unsafe_code)]

use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::PathBuf;

struct Locale {
    code: String,
    name: String,
    desktop: BTreeMap<String, String>,
    groups: BTreeMap<String, String>,
    labels: BTreeMap<String, String>,
}

fn main() {
    generate_i18n();
    let ico_path = PathBuf::from("../../assets/brand/icon.ico");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={}", ico_path.display());

    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os == "macos" && cfg!(target_os = "macos") {
        println!("cargo:rerun-if-changed=macos_url.m");
        let object = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR missing"))
            .join("macos_url.o");
        let status = std::process::Command::new("xcrun")
            .args(["clang", "-fobjc-arc", "-c", "macos_url.m", "-o"])
            .arg(&object)
            .status()
            .expect("Xcode Command Line Tools are required");
        assert!(status.success(), "Could not build macOS URL handler");
        println!("cargo:rustc-link-arg-bins={}", object.display());
        println!("cargo:rustc-link-lib=framework=AppKit");
    }
    if target_os != "windows" {
        return;
    }

    let target_env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_env == "msvc" {
        // Reserve an 8 MiB main-thread stack (matching Linux) so Typst layout,
        // egui, and Windows GPU driver initialization never hit STATUS_STACK_OVERFLOW.
        println!("cargo:rustc-link-arg-bins=/STACK:8388608");
        let ico = fs::read(&ico_path).expect("failed to read ../../assets/brand/icon.ico");
        let res = build_icon_res(&ico);
        let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR missing"));
        let res_path = out_dir.join("eqntide_icon.res");
        fs::write(&res_path, &res).expect("failed to write eqntide_icon.res");
        println!("cargo:rustc-link-arg={}", res_path.display());
    } else {
        println!("cargo:rustc-link-arg-bins=-Wl,--stack,8388608");
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../assets/brand/icon.ico");
        res.compile()
            .expect("failed to compile Windows icon resource");
    }
}

fn build_icon_res(ico: &[u8]) -> Vec<u8> {
    assert!(ico.len() >= 6, "Invalid ICO header");
    assert_eq!(le_u16(ico, 0), 0, "ICO reserved must be 0");
    assert_eq!(le_u16(ico, 2), 1, "ICO type must be 1");
    let count = le_u16(ico, 4) as usize;
    assert!(
        count > 0 && ico.len() >= 6 + count * 16,
        "Truncated ICO directory"
    );

    let mut res = Vec::with_capacity(ico.len() + 256);
    // Standard 32-byte empty Win32 .res header
    res.extend_from_slice(&[
        0x00, 0x00, 0x00, 0x00, 0x20, 0x00, 0x00, 0x00, 0xff, 0xff, 0x00, 0x00, 0xff, 0xff, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00,
    ]);

    let mut group_icon = Vec::with_capacity(6 + count * 14);
    group_icon.extend_from_slice(&0u16.to_le_bytes()); // idReserved
    group_icon.extend_from_slice(&1u16.to_le_bytes()); // idType = 1 (ICON)
    group_icon.extend_from_slice(&(count as u16).to_le_bytes());

    for i in 0..count {
        let dir_off = 6 + i * 16;
        let width = ico[dir_off];
        let height = ico[dir_off + 1];
        let color_count = ico[dir_off + 2];
        let reserved = ico[dir_off + 3];
        let planes = le_u16(ico, dir_off + 4).max(1);
        let bit_count = le_u16(ico, dir_off + 6).max(32);
        let bytes_in_res = le_u32(ico, dir_off + 8) as usize;
        let img_offset = le_u32(ico, dir_off + 12) as usize;
        let icon_id = (i + 1) as u16;

        let img = &ico[img_offset..img_offset + bytes_in_res];
        push_res_entry(&mut res, 3 /* RT_ICON */, icon_id, img);

        group_icon.push(width);
        group_icon.push(height);
        group_icon.push(color_count);
        group_icon.push(reserved);
        group_icon.extend_from_slice(&planes.to_le_bytes());
        group_icon.extend_from_slice(&bit_count.to_le_bytes());
        group_icon.extend_from_slice(&(bytes_in_res as u32).to_le_bytes());
        group_icon.extend_from_slice(&icon_id.to_le_bytes());
    }

    push_res_entry(&mut res, 14 /* RT_GROUP_ICON */, 1, &group_icon);
    res
}

fn push_res_entry(out: &mut Vec<u8>, res_type: u16, res_id: u16, data: &[u8]) {
    let data_size = data.len() as u32;
    let header_size: u32 = 32;
    out.extend_from_slice(&data_size.to_le_bytes());
    out.extend_from_slice(&header_size.to_le_bytes());
    // Type: 0xFFFF + integer ID
    out.extend_from_slice(&0xFFFFu16.to_le_bytes());
    out.extend_from_slice(&res_type.to_le_bytes());
    // Name: 0xFFFF + integer ID
    out.extend_from_slice(&0xFFFFu16.to_le_bytes());
    out.extend_from_slice(&res_id.to_le_bytes());
    // DataVersion, MemoryFlags (MOVEABLE|PURE|DISCARDABLE), LanguageId (0x0409), Version, Characteristics
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0x1030u16.to_le_bytes());
    out.extend_from_slice(&0x0409u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(data);
    while !out.len().is_multiple_of(4) {
        out.push(0);
    }
}

fn le_u16(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}

fn le_u32(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ])
}

// Locale inputs are validated before native platform resources are compiled.
fn generate_i18n() {
    let root = PathBuf::from("../../locales");
    let manifest_path = root.join("manifest.json");
    println!("cargo:rerun-if-changed={}", manifest_path.display());
    let Value::Array(entries) = read_json(&manifest_path) else {
        panic!("manifest.json must be an array");
    };
    assert!(!entries.is_empty(), "manifest.json must not be empty");
    let mut languages = Vec::new();
    let mut codes = BTreeSet::new();
    for entry in entries {
        let object = entry.as_object().expect("manifest entries must be objects");
        let code = object
            .get("code")
            .and_then(Value::as_str)
            .expect("missing or invalid language code");
        let name = object
            .get("name")
            .and_then(Value::as_str)
            .expect("missing or invalid native name");
        assert!(is_locale_code(code), "invalid language code: {code}");
        assert!(codes.insert(code.to_owned()), "duplicate language: {code}");
        assert!(!name.trim().is_empty(), "empty native name: {code}");
        let mut catalogs = Vec::new();
        for filename in ["desktop.json", "palette.json"] {
            let path = root.join(code).join(filename);
            println!("cargo:rerun-if-changed={}", path.display());
            catalogs.push(read_json(&path));
        }
        let desktop = string_map(&catalogs[0]);
        assert!(
            code != "en" || !desktop.is_empty(),
            "desktop catalog must not be empty: {code}"
        );
        let palette = catalogs[1]
            .as_object()
            .expect("palette catalog must be an object");
        languages.push(Locale {
            code: code.to_owned(),
            name: name.to_owned(),
            desktop,
            groups: string_map(palette.get("groups").expect("palette requires groups")),
            labels: string_map(palette.get("labels").expect("palette requires labels")),
        });
    }
    let english = languages
        .iter()
        .find(|locale| locale.code == "en")
        .expect("manifest.json must contain en");
    let mut variants = BTreeSet::new();
    for key in english.desktop.keys() {
        assert!(
            variants.insert(pascal_case(key)),
            "TextKey variant collision: {key}"
        );
    }
    for locale in &languages {
        for (key, value) in &locale.desktop {
            let canonical = english
                .desktop
                .get(key)
                .unwrap_or_else(|| panic!("unknown desktop key in {}: {key}", locale.code));
            assert_eq!(
                placeholders(value),
                placeholders(canonical),
                "placeholder mismatch in {}: {key}",
                locale.code
            );
        }
    }
    let mut output = String::from("/// Supported desktop interface languages.\n#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]\npub(crate) enum Language {\n");
    for locale in &languages {
        if locale.code == "en" {
            output.push_str("#[default]\n");
        }
        output.push_str(&format!(
            "/// {}.\n{},\n",
            locale.code,
            language_variant(&locale.code)
        ));
    }
    output.push_str("}\nimpl Language {\n/// All languages in manifest order.\npub(crate) const ALL: &'static [Self] = &[\n");
    for locale in &languages {
        output.push_str(&format!("Self::{},\n", language_variant(&locale.code)));
    }
    output.push_str("];\n");
    for (method, field) in [("code", false), ("native_name", true)] {
        output.push_str(&format!("/// Stable language metadata.\npub(crate) const fn {method}(self) -> &'static str {{ match self {{\n"));
        for locale in &languages {
            let value = if field { &locale.name } else { &locale.code };
            output.push_str(&format!(
                "Self::{} => {value:?},\n",
                language_variant(&locale.code)
            ));
        }
        output.push_str("}}\n");
    }
    output.push_str("/// Parse a language code, ignoring case and outer whitespace.\npub(crate) fn from_code(raw: &str) -> Option<Self> { let raw = raw.trim();\n");
    for locale in &languages {
        output.push_str(&format!(
            "if raw.eq_ignore_ascii_case({:?}) {{ return Some(Self::{}); }}\n",
            locale.code,
            language_variant(&locale.code)
        ));
    }
    output.push_str("None\n}}\nimpl serde::Serialize for Language { fn serialize<Serializer: serde::Serializer>(&self, serializer: Serializer) -> Result<Serializer::Ok, Serializer::Error> { serializer.serialize_str(self.code()) } }\nimpl<'de> serde::Deserialize<'de> for Language { fn deserialize<Deserializer: serde::Deserializer<'de>>(deserializer: Deserializer) -> Result<Self, Deserializer::Error> { let raw = <String as serde::Deserialize>::deserialize(deserializer)?; Self::from_code(&raw).ok_or_else(|| serde::de::Error::custom(format!(\"unknown language: {raw}\"))) } }\n/// Stable keys from the English desktop catalog.\n#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]\npub(crate) enum TextKey {\n");
    for key in english.desktop.keys() {
        output.push_str(&format!("/// {key}.\n{},\n", pascal_case(key)));
    }
    output.push_str("}\n/// Resolve text with an English fallback.\npub(crate) const fn lookup_text(lang: Language, key: TextKey) -> &'static str { match lang {\n");
    for locale in &languages {
        output.push_str(&format!(
            "Language::{} => match key {{\n",
            language_variant(&locale.code)
        ));
        for (key, canonical) in &english.desktop {
            let value = locale.desktop.get(key).unwrap_or(canonical);
            output.push_str(&format!("TextKey::{} => {value:?},\n", pascal_case(key)));
        }
        output.push_str("},\n");
    }
    output.push_str("}}\n");
    for groups in [true, false] {
        let function = if groups {
            "lookup_palette_group"
        } else {
            "lookup_palette_label"
        };
        output.push_str(&format!("/// Resolve a palette label with an English fallback.\npub(crate) fn {function}(lang: Language, label: &str) -> Option<&'static str> {{ match lang {{\n"));
        let canonical = if groups {
            &english.groups
        } else {
            &english.labels
        };
        for locale in &languages {
            let translated = if groups {
                &locale.groups
            } else {
                &locale.labels
            };
            let mut merged = canonical.clone();
            merged.extend(translated.clone());
            if merged.is_empty() {
                output.push_str(&format!(
                    "Language::{} => {{ let _ = label; None }},\n",
                    language_variant(&locale.code)
                ));
                continue;
            }
            output.push_str(&format!(
                "Language::{} => match label {{\n",
                language_variant(&locale.code)
            ));
            for (key, value) in merged {
                output.push_str(&format!("{key:?} => Some({value:?}),\n"));
            }
            output.push_str("_ => None,\n},\n");
        }
        output.push_str("}}\n");
    }
    output.push_str("/// Canonical names and typed keys for catalog coverage checks.\n#[cfg(test)]\npub(crate) const ALL_TEXT_KEYS: &[(&str, TextKey)] = &[\n");
    for key in english.desktop.keys() {
        output.push_str(&format!("({key:?}, TextKey::{}),\n", pascal_case(key)));
    }
    output.push_str("];\n/// Whether this language explicitly defines the requested key.\n#[cfg(test)]\npub(crate) fn has_translation(lang: Language, key: TextKey) -> bool { match lang {\n");
    for locale in &languages {
        output.push_str(&format!(
            "Language::{} => {{\n",
            language_variant(&locale.code)
        ));
        if locale.desktop.len() == english.desktop.len() {
            output.push_str("let _ = key; true\n");
        } else if locale.desktop.is_empty() {
            output.push_str("let _ = key; false\n");
        } else {
            output.push_str("matches!(key,\n");
            output.push_str(
                &locale
                    .desktop
                    .keys()
                    .map(|key| format!("TextKey::{}", pascal_case(key)))
                    .collect::<Vec<_>>()
                    .join(" | "),
            );
            output.push_str(")\n");
        }
        output.push_str("},\n");
    }
    output.push_str("}}\n");
    let destination =
        PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR missing")).join("i18n_gen.rs");
    fs::write(destination, output).expect("could not write i18n_gen.rs");
}

fn read_json(path: &std::path::Path) -> Value {
    let source = fs::read(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    parse_json(&source).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn parse_json(source: &[u8]) -> Result<Value, String> {
    let parsed = serde_json::from_slice(source).map_err(|error| error.to_string())?;
    if count_key_separators(source) != count_object_fields(&parsed) {
        return Err("duplicate JSON object key".into());
    }
    Ok(parsed)
}

// Outside strings, every colon in a valid JSON document separates a key from its value.
fn count_key_separators(source: &[u8]) -> usize {
    let mut count = 0;
    let mut in_string = false;
    let mut escaped = false;
    for &byte in source {
        match byte {
            _ if escaped => escaped = false,
            b'\\' if in_string => escaped = true,
            b'"' => in_string = !in_string,
            b':' if !in_string => count += 1,
            _ => {}
        }
    }
    count
}

fn count_object_fields(value: &Value) -> usize {
    match value {
        Value::Object(fields) => {
            fields.len() + fields.values().map(count_object_fields).sum::<usize>()
        }
        Value::Array(items) => items.iter().map(count_object_fields).sum(),
        _ => 0,
    }
}

fn string_map(value: &Value) -> BTreeMap<String, String> {
    value
        .as_object()
        .expect("catalog must be an object")
        .iter()
        .map(|(key, value)| {
            let text = value
                .as_str()
                .unwrap_or_else(|| panic!("catalog entry {key} must be a string"));
            (key.clone(), text.to_owned())
        })
        .collect()
}

fn is_locale_code(code: &str) -> bool {
    !code.is_empty()
        && code.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'-' | b'_')
        })
}

fn language_variant(code: &str) -> String {
    if code != "self" && code.bytes().all(|byte| byte.is_ascii_lowercase()) {
        return pascal_case(code);
    }
    // Encode codes with separators or digits without colliding with existing language names.
    let mut variant = String::from("Locale");
    for byte in code.bytes() {
        write!(variant, "{byte:02X}").expect("writing to a string cannot fail");
    }
    variant
}

fn pascal_case(raw: &str) -> String {
    let mut output = String::new();
    for segment in raw.split(['.', '_', '-']) {
        assert!(
            !segment.is_empty() && segment.bytes().all(|byte| byte.is_ascii_alphanumeric()),
            "invalid catalog identifier: {raw}"
        );
        let mut characters = segment.chars();
        let first = characters.next().expect("nonempty segment");
        assert!(
            first.is_ascii_alphabetic(),
            "identifier must start with a letter: {raw}"
        );
        output.extend(first.to_uppercase());
        output.extend(characters);
    }
    assert_ne!(output, "Self", "reserved catalog identifier: {raw}");
    output
}

fn placeholders(value: &str) -> BTreeSet<&str> {
    let mut names = BTreeSet::new();
    let mut token_start = None;
    for (offset, character) in value.char_indices() {
        match character {
            '{' => token_start = Some(offset + 1),
            '}' => {
                if let Some(start) = token_start.take() {
                    if start < offset {
                        names.insert(&value[start..offset]);
                    }
                }
            }
            character if character.is_ascii_alphanumeric() || character == '_' => {}
            _ => token_start = None,
        }
    }
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(source: &str) -> Result<Value, String> {
        parse_json(source.as_bytes())
    }

    #[test]
    fn parses_unicode_escapes_and_all_json_value_types() {
        let parsed = parse(r#"{"text":"Tiếng Việt\n\r\t\"\\\/\b\f\u0041\uD83D\uDE00","values":[null,true,false,0,-12.3e+4]}"#).unwrap();
        assert_eq!(
            parsed["text"].as_str().unwrap(),
            "Tiếng Việt\n\r\t\"\\/\u{8}\u{c}A😀"
        );
        assert!(parse(" \t\n[{}, [], -0, 12E-4]\r ").is_ok());
    }

    #[test]
    fn rejects_malformed_json_and_decoded_duplicate_keys() {
        for source in [
            "",
            "{} []",
            "[1,]",
            "{\"key\":true,}",
            "[01]",
            "[1.]",
            "[1e]",
            "[-]",
            "[+1]",
            "[NaN]",
            "[tru]",
            "[falsex]",
            "{key:1}",
            "\"raw\nnewline\"",
            r#""\x20""#,
            r#""\uD800""#,
            r#""\uDC00""#,
            r#""\uD800\u0041""#,
            r#""\uXXXX""#,
            r#""\u123""#,
            "\"unterminated",
            r#"{"name":"one","\u006eame":"two"}"#,
            r#"{"nested":{"key":1,"key":2}}"#,
        ] {
            assert!(parse(source).is_err(), "accepted malformed JSON: {source}");
        }
        assert!(parse(&format!("{}0{}", "[".repeat(130), "]".repeat(130))).is_err());
    }

    #[test]
    fn locale_codes_match_addin_tooling_and_produce_distinct_identifiers() {
        let codes = [
            "en", "vi", "self", "pt-br", "pt_br", "es-419", "_9", "1", "-",
        ];
        assert!(codes.into_iter().all(is_locale_code));
        let variants: BTreeSet<_> = codes.into_iter().map(language_variant).collect();
        assert_eq!(variants.len(), codes.len());
        assert!(variants
            .iter()
            .all(|variant| { variant.as_bytes()[0].is_ascii_alphabetic() && variant != "Self" }));
        for invalid in ["", "EN", "en.us", "en us", "é", "../en"] {
            assert!(!is_locale_code(invalid));
        }
    }

    #[test]
    fn token_sets_ignore_literal_braces_and_preserve_nested_tokens() {
        assert_eq!(
            placeholders("{count} / {count}: {name}"),
            BTreeSet::from(["count", "name"])
        );
        assert_eq!(
            placeholders("{ } {\\{name} ...} {"),
            BTreeSet::from(["name"])
        );
        assert_eq!(
            pascal_case("settings.appearance.title"),
            "SettingsAppearanceTitle"
        );
    }
}
