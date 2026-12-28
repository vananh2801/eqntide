//! Search and category filtering for shortcut rows.

use crate::{
    app::{App, ShortcutCategoryFilter},
    palette,
    shortcuts::ShortcutChord,
};
use std::sync::Arc;

impl App {
    /// Compare exact inputs so replacing bindings also invalidates the result.
    pub(super) fn cached_palette_rows(&self, ui: &eframe::egui::Ui) -> Arc<[PaletteShortcutRow]> {
        let id = ui.make_persistent_id("shortcut-results");
        let query = self.shortcut_ui.shortcut_search.trim();
        if let Some(result) = ui.data(|data| data.get_temp::<Arc<FilterResult>>(id)) {
            if result.filter == self.shortcut_ui.shortcut_filter
                && result.language == self.persisted.language
                && result.query == query
                && result.bindings == self.shortcut_ui.shortcuts
            {
                return result.rows.clone();
            }
        }
        let rows: Arc<[_]> = self.filtered_palette_rows().into();
        let result = FilterResult {
            query: query.into(),
            filter: self.shortcut_ui.shortcut_filter,
            language: self.persisted.language,
            bindings: self.shortcut_ui.shortcuts.clone(),
            rows: rows.clone(),
        };
        ui.data_mut(|data| data.insert_temp(id, Arc::new(result)));
        rows
    }

    /// Collects rows matching the selected filters.
    pub(super) fn filtered_palette_rows(&self) -> Vec<PaletteShortcutRow> {
        crate::perf::diagnostics::count("shortcut-filter");
        let query = self.shortcut_ui.shortcut_search.trim().to_lowercase();
        let mut rows = Vec::new();
        for group in palette::UI_GROUPS {
            if let ShortcutCategoryFilter::Group(selected_group) = self.shortcut_ui.shortcut_filter
            {
                if group.id != selected_group {
                    continue;
                }
            }
            for &(_, label, source) in palette::items_for_ui_group(group.id) {
                let binding = self.shortcut_ui.shortcuts.binding_for(source);
                if self.shortcut_ui.shortcut_filter == ShortcutCategoryFilter::AssignedOnly
                    && binding.is_none()
                {
                    continue;
                }
                if !query.is_empty()
                    && !matches_query(self.persisted.language, &query, label, source, binding)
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

struct FilterResult {
    query: String,
    filter: ShortcutCategoryFilter,
    language: crate::i18n::Language,
    bindings: crate::shortcuts::ShortcutMap,
    rows: Arc<[PaletteShortcutRow]>,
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

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui;
    #[test]
    fn scrolling_reuses_results_until_inputs_change() {
        let (sender, receiver) = std::sync::mpsc::channel();
        let mut app = App::from_parts(None, crate::EventSender::new(sender), receiver, vec![]);
        let ctx = egui::Context::default();
        ctx.run_ui(Default::default(), |ui| {
            let all = app.cached_palette_rows(ui);
            assert!(Arc::ptr_eq(&all, &app.cached_palette_rows(ui)));
            app.shortcut_ui.shortcut_filter = ShortcutCategoryFilter::AssignedOnly;
            let assigned = app.cached_palette_rows(ui);
            assert!(assigned.len() < all.len());
            app.shortcut_ui.shortcuts.clear_binding(assigned[0].source);
            assert_eq!(app.cached_palette_rows(ui).len() + 1, assigned.len());
            app.shortcut_ui.shortcuts = crate::shortcuts::ShortcutMap::default_map();
            assert_eq!(app.cached_palette_rows(ui).len(), assigned.len());
            app.shortcut_ui.shortcut_search = "__no_match__".into();
            assert!(app.cached_palette_rows(ui).is_empty());
        })
        .textures_delta
        .clear();
    }
}
