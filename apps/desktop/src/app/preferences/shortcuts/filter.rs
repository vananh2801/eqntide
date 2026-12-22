//! Search and category filtering for shortcut rows.

use crate::{
    app::{App, ShortcutCategoryFilter},
    palette,
    shortcuts::ShortcutChord,
};

impl App {
    /// Collects rows matching the selected filters.
    pub(super) fn filtered_palette_rows(&self) -> Vec<PaletteShortcutRow> {
        let query = self.shortcut_search.trim().to_lowercase();
        let mut rows = Vec::new();
        for group in palette::UI_GROUPS {
            if let ShortcutCategoryFilter::Group(selected_group) = self.shortcut_filter {
                if group.id != selected_group {
                    continue;
                }
            }
            for &(_, label, source) in palette::items_for_ui_group(group.id) {
                let binding = self.shortcuts.binding_for(source);
                if self.shortcut_filter == ShortcutCategoryFilter::AssignedOnly && binding.is_none()
                {
                    continue;
                }
                if !query.is_empty()
                    && !matches_query(self.language, &query, label, source, binding)
                {
                    continue;
                }
                rows.push(PaletteShortcutRow { label, source });
            }
        }
        rows
    }
}

/// Palette item shown in the filtered list.
pub(super) struct PaletteShortcutRow {
    /// Display label.
    pub(super) label: &'static str,
    /// Palette source.
    pub(super) source: &'static str,
}

fn matches_query(
    language: crate::i18n::Language,
    query: &str,
    label: &str,
    source: &str,
    binding: Option<ShortcutChord>,
) -> bool {
    if crate::i18n::palette_item_label(language, label)
        .to_lowercase()
        .contains(query)
        || label.to_lowercase().contains(query)
        || source.to_lowercase().contains(query)
        || palette::tooltip_source(source)
            .to_lowercase()
            .contains(query)
    {
        return true;
    }
    binding.is_some_and(|chord| chord.to_canonical_string().to_lowercase().contains(query))
}
