//! Textbook geometry SVG icon variants for `\backsim` and `\parallel`.
//!
//! Kept outside `assets/icons/sources/palette*/` so the generated icon manifests
//! and `tests/python/test_icons.py` retain exact upstream file counts and hashes.

use crate::settings::IconStyle;

/// Outline SVG for textbook `\backsim` (`∽`), rising from bottom-left to top-right.
const BACKSIM_OUTLINE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="26" viewBox="0 0 40 26" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M16.2 9.9 C13.2 9.9 13.0 15.8 16.5 15.8 C19.5 15.8 20.5 10.2 23.5 10.2 C27.0 10.2 26.8 16.1 23.8 16.1" /></svg>"#;

/// Outline SVG for textbook `\parallel` (`⫽`), slanted double slashes.
const PARALLEL_OUTLINE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="26" viewBox="0 0 40 26" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M20.9 5.5 L14.9 20.5 M25.1 5.5 L19.1 20.5" /></svg>"#;

/// Math SVG for textbook `\backsim`, extracted from STIX Two Math `U+223E` flipped vertically.
const BACKSIM_MATH: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="26" viewBox="0 0 40 26" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M25.816 13.161 Q25.816 12.022 25.139 11.452 Q24.461 10.882 23.408 10.882 Q22.741 10.882 22.29 11.13 Q21.838 11.377 21.516 11.721 Q21 12.28 20.494 13 Q19.989 13.72 19.538 14.397 Q19.086 15.075 18.699 15.505 Q18.226 16.042 17.721 16.3 Q17.216 16.558 16.528 16.558 Q15.797 16.558 15.109 16.117 Q14.421 15.677 13.969 14.881 Q13.518 14.086 13.518 12.968 Q13.518 12.172 13.862 11.355 Q14.206 10.538 14.894 9.99 Q15.582 9.442 16.614 9.442 L16.614 10.882 Q15.625 10.882 14.904 11.345 Q14.184 11.807 14.184 12.839 Q14.184 13.978 14.861 14.537 Q15.539 15.096 16.592 15.096 Q17.194 15.096 17.613 14.924 Q18.033 14.752 18.377 14.387 Q18.742 14.043 19.162 13.484 Q19.581 12.925 20.021 12.28 Q20.462 11.635 20.903 11.065 Q21.344 10.495 21.795 10.13 Q22.161 9.807 22.602 9.624 Q23.042 9.442 23.58 9.442 Q24.289 9.442 24.956 9.829 Q25.622 10.216 26.052 11 Q26.482 11.785 26.482 12.925 Q26.482 14.064 26.16 14.774 Q25.837 15.483 25.353 15.87 Q24.87 16.257 24.375 16.408 Q23.881 16.558 23.515 16.558 L23.515 15.096 Q24.526 15.096 25.171 14.623 Q25.816 14.15 25.816 13.161 Z" fill="currentColor" stroke="none" /></svg>"#;

/// Math SVG for textbook `\parallel`, extracted from STIX Two Math `U+2AFD`.
const PARALLEL_MATH: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="26" viewBox="0 0 40 26" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M22.709 2.734 L14.797 23.266 L13.206 23.266 L21.118 2.734 L22.709 2.734 Z M26.794 2.734 L18.861 23.266 L17.27 23.266 L25.203 2.734 L26.794 2.734 Z" fill="currentColor" stroke="none" /></svg>"#;

/// Returns a textbook SVG override for `\backsim` or `\parallel`, if applicable.
pub(super) fn source_svg_textbook(source: &str, style: IconStyle) -> Option<&'static [u8]> {
    match (source, style) {
        (r"\backsim", IconStyle::Math) => Some(BACKSIM_MATH),
        (r"\backsim", IconStyle::Outline) => Some(BACKSIM_OUTLINE),
        (r"\parallel", IconStyle::Math) => Some(PARALLEL_MATH),
        (r"\parallel", IconStyle::Outline) => Some(PARALLEL_OUTLINE),
        _ => None,
    }
}
