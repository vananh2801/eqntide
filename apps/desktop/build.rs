//! Generates validated locale catalogs and configures native platform resources.
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;

struct Locale {
    code: String,
    name: String,
    desktop: BTreeMap<String, String>,
    groups: BTreeMap<String, String>,
    labels: BTreeMap<String, String>,
}

#[derive(Debug, PartialEq)]
enum Json {
    Object(BTreeMap<String, Json>),
    Array(Vec<Json>),
    String(String),
    Scalar,
}

impl Json {
    fn object(&self) -> &BTreeMap<String, Self> {
        let Self::Object(object) = self else {
            panic!("expected a JSON object");
        };
        object
    }

    fn string(&self) -> &str {
        let Self::String(string) = self else {
            panic!("expected a JSON string");
        };
        string
    }
}

struct JsonParser<'a> {
    source: &'a str,
    offset: usize,
}

impl JsonParser<'_> {
    fn parse(mut self) -> Result<Json, String> {
        let value = self.value(0)?;
        self.whitespace();
        if self.offset != self.source.len() {
            return self.fail("trailing JSON input");
        }
        Ok(value)
    }

    fn value(&mut self, depth: usize) -> Result<Json, String> {
        if depth > 128 {
            return self.fail("JSON nesting limit exceeded");
        }
        self.whitespace();
        match self.peek() {
            Some(b'"') => self.string().map(Json::String),
            Some(b'{') => {
                self.offset += 1;
                let mut object = BTreeMap::new();
                if self.consume(b'}') {
                    return Ok(Json::Object(object));
                }
                loop {
                    self.whitespace();
                    let key = self.string()?;
                    self.expect(b':')?;
                    let value = self.value(depth + 1)?;
                    if object.insert(key.clone(), value).is_some() {
                        return self.fail(&format!("duplicate object key: {key}"));
                    }
                    if self.consume(b'}') {
                        break;
                    }
                    self.expect(b',')?;
                }
                Ok(Json::Object(object))
            }
            Some(b'[') => {
                self.offset += 1;
                let mut array = Vec::new();
                if self.consume(b']') {
                    return Ok(Json::Array(array));
                }
                loop {
                    array.push(self.value(depth + 1)?);
                    if self.consume(b']') {
                        break;
                    }
                    self.expect(b',')?;
                }
                Ok(Json::Array(array))
            }
            Some(b't' | b'f' | b'n') => {
                let literal = match self.peek() {
                    Some(b't') => "true",
                    Some(b'f') => "false",
                    _ => "null",
                };
                if !self.source[self.offset..].starts_with(literal) {
                    return self.fail("invalid JSON literal");
                }
                self.offset += literal.len();
                Ok(Json::Scalar)
            }
            Some(b'-' | b'0'..=b'9') => self.number(),
            _ => self.fail("expected JSON value"),
        }
    }

    fn string(&mut self) -> Result<String, String> {
        if self.peek() != Some(b'"') {
            return self.fail("expected JSON string");
        }
        self.offset += 1;
        let mut output = String::new();
        loop {
            match self.peek() {
                None => return self.fail("unterminated JSON string"),
                Some(b'"') => {
                    self.offset += 1;
                    return Ok(output);
                }
                Some(b'\\') => {
                    self.offset += 1;
                    let escape = self.peek().ok_or_else(|| "truncated escape".to_owned())?;
                    self.offset += 1;
                    match escape {
                        b'"' | b'\\' | b'/' => output.push(char::from(escape)),
                        b'b' => output.push('\u{0008}'),
                        b'f' => output.push('\u{000c}'),
                        b'n' => output.push('\n'),
                        b'r' => output.push('\r'),
                        b't' => output.push('\t'),
                        b'u' => {
                            let first = self.hex_quad()?;
                            let scalar = if (0xd800..=0xdbff).contains(&first) {
                                if !self.source[self.offset..].starts_with("\\u") {
                                    return self.fail("missing low surrogate");
                                }
                                self.offset += 2;
                                let second = self.hex_quad()?;
                                if !(0xdc00..=0xdfff).contains(&second) {
                                    return self.fail("invalid low surrogate");
                                }
                                0x10000 + ((first - 0xd800) << 10) + second - 0xdc00
                            } else {
                                first
                            };
                            output.push(
                                char::from_u32(scalar)
                                    .ok_or_else(|| "invalid Unicode scalar".to_owned())?,
                            );
                        }
                        _ => return self.fail("invalid JSON escape"),
                    }
                }
                Some(0..=31) => return self.fail("unescaped control character"),
                Some(_) => {
                    let character = self.source[self.offset..]
                        .chars()
                        .next()
                        .expect("valid UTF-8");
                    output.push(character);
                    self.offset += character.len_utf8();
                }
            }
        }
    }

    fn hex_quad(&mut self) -> Result<u32, String> {
        let mut value = 0;
        for _ in 0..4 {
            let digit = self
                .peek()
                .and_then(|byte| char::from(byte).to_digit(16))
                .ok_or_else(|| "invalid Unicode escape".to_owned())?;
            self.offset += 1;
            value = value * 16 + digit;
        }
        Ok(value)
    }

    fn number(&mut self) -> Result<Json, String> {
        if self.peek() == Some(b'-') {
            self.offset += 1;
        }
        match self.peek() {
            Some(b'0') => self.offset += 1,
            Some(b'1'..=b'9') => self.digits(),
            _ => return self.fail("invalid JSON number"),
        }
        if self.peek() == Some(b'.') {
            self.offset += 1;
            self.required_digits()?;
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.offset += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.offset += 1;
            }
            self.required_digits()?;
        }
        Ok(Json::Scalar)
    }

    fn required_digits(&mut self) -> Result<(), String> {
        let start = self.offset;
        self.digits();
        if self.offset == start {
            return self.fail("expected number digits");
        }
        Ok(())
    }

    fn digits(&mut self) {
        while self.peek().is_some_and(|byte| byte.is_ascii_digit()) {
            self.offset += 1;
        }
    }

    fn whitespace(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\r' | b'\n' | b'\t')) {
            self.offset += 1;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.source.as_bytes().get(self.offset).copied()
    }

    fn consume(&mut self, expected: u8) -> bool {
        self.whitespace();
        if self.peek() != Some(expected) {
            return false;
        }
        self.offset += 1;
        true
    }

    fn expect(&mut self, expected: u8) -> Result<(), String> {
        if self.consume(expected) {
            Ok(())
        } else {
            self.fail("unexpected JSON token")
        }
    }

    fn fail<T>(&self, message: &str) -> Result<T, String> {
        Err(format!("{message} at byte {}", self.offset))
    }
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
    let Json::Array(entries) = read_json(&manifest_path) else {
        panic!("manifest.json must be an array");
    };
    assert!(!entries.is_empty(), "manifest.json must not be empty");
    let mut languages = Vec::new();
    let mut codes = BTreeSet::new();
    for entry in entries {
        let object = entry.object();
        let code = object.get("code").expect("missing language code").string();
        let name = object.get("name").expect("missing native name").string();
        assert!(
            !code.is_empty() && code.bytes().all(|byte| byte.is_ascii_lowercase()),
            "language codes must contain only ASCII lowercase letters: {code}"
        );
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
        let palette = catalogs[1].object();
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
            pascal_case(&locale.code)
        ));
    }
    output.push_str("}\nimpl Language {\n/// All languages in manifest order.\npub(crate) const ALL: &'static [Self] = &[\n");
    for locale in &languages {
        output.push_str(&format!("Self::{},\n", pascal_case(&locale.code)));
    }
    output.push_str("];\n");
    for (method, field) in [("code", false), ("native_name", true)] {
        output.push_str(&format!("/// Stable language metadata.\npub(crate) const fn {method}(self) -> &'static str {{ match self {{\n"));
        for locale in &languages {
            let value = if field { &locale.name } else { &locale.code };
            output.push_str(&format!(
                "Self::{} => {value:?},\n",
                pascal_case(&locale.code)
            ));
        }
        output.push_str("}}\n");
    }
    output.push_str("/// Parse a language code, ignoring case and outer whitespace.\npub(crate) fn from_code(raw: &str) -> Option<Self> { let raw = raw.trim();\n");
    for locale in &languages {
        output.push_str(&format!(
            "if raw.eq_ignore_ascii_case({:?}) {{ return Some(Self::{}); }}\n",
            locale.code,
            pascal_case(&locale.code)
        ));
    }
    output.push_str("None\n}}\nimpl serde::Serialize for Language { fn serialize<Serializer: serde::Serializer>(&self, serializer: Serializer) -> Result<Serializer::Ok, Serializer::Error> { serializer.serialize_str(self.code()) } }\nimpl<'de> serde::Deserialize<'de> for Language { fn deserialize<Deserializer: serde::Deserializer<'de>>(deserializer: Deserializer) -> Result<Self, Deserializer::Error> { let raw = <String as serde::Deserialize>::deserialize(deserializer)?; Self::from_code(&raw).ok_or_else(|| serde::de::Error::custom(format!(\"unknown language: {raw}\"))) } }\n/// Stable keys from the English desktop catalog.\n#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]\npub(crate) enum TextKey {\n");
    for key in english.desktop.keys() {
        output.push_str(&format!("/// {key}.\n{},\n", pascal_case(key)));
    }
    output.push_str("}\n/// Resolve text with an English fallback.\npub(crate) const fn lookup_text(lang: Language, key: TextKey) -> &'static str { match lang {\n");
    for locale in &languages {
        output.push_str(&format!(
            "Language::{} => match key {{\n",
            pascal_case(&locale.code)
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
                    pascal_case(&locale.code)
                ));
                continue;
            }
            output.push_str(&format!(
                "Language::{} => match label {{\n",
                pascal_case(&locale.code)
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
        output.push_str(&format!("Language::{} => {{\n", pascal_case(&locale.code)));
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

fn read_json(path: &std::path::Path) -> Json {
    let source =
        fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    JsonParser {
        source: &source,
        offset: 0,
    }
    .parse()
    .unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn string_map(value: &Json) -> BTreeMap<String, String> {
    value
        .object()
        .iter()
        .map(|(key, value)| (key.clone(), value.string().to_owned()))
        .collect()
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

    fn parse(source: &str) -> Result<Json, String> {
        JsonParser { source, offset: 0 }.parse()
    }

    #[test]
    fn parses_unicode_escapes_and_all_json_value_types() {
        let parsed = parse(r#"{"text":"Tiếng Việt\n\r\t\"\\\/\b\f\u0041\uD83D\uDE00","values":[null,true,false,0,-12.3e+4]}"#).unwrap();
        assert_eq!(
            parsed.object()["text"].string(),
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
