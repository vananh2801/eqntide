//! Generated palette SVG source lookup; regenerate with scripts/assets/generate_palette_icons.py.

mod part_0;
mod part_1;
mod part_2;
mod part_3;
mod part_4;
mod part_5;
mod part_6;
mod part_7;

/// Finds the bundled SVG for a canonical catalog source.
pub(crate) fn source_svg(source: &str) -> Option<&'static [u8]> {
    [
        part_0::SOURCES,
        part_1::SOURCES,
        part_2::SOURCES,
        part_3::SOURCES,
        part_4::SOURCES,
        part_5::SOURCES,
        part_6::SOURCES,
        part_7::SOURCES,
    ]
    .into_iter()
    .flatten()
    .find_map(|(candidate, bytes)| (*candidate == source).then_some(*bytes))
}
