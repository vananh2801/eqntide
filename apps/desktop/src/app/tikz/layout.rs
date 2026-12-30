//! Cached TikZ analysis, styled text layout, and row-aligned gutter painting.

use super::{
    highlight::{ThemeColorKey, TikzHighlightRole, TikzSyntaxPalette},
    scanner::{self, TikzScan, TikzTokenKind},
};
use crate::theme::{CanvasPalette, ThemeTokens};
use eframe::egui::{self, layers::ShapeIdx, text_edit::TextEditOutput, Align2, FontId, Rect};
use std::{borrow::Cow, sync::Arc};

const BLOCK_LINES: usize = 64;
const GUTTER_PADDING: f32 = 8.0;
const WRAP_INDENT_TAB: &str = "  ";

/// Source analysis shared by syntax highlighting and completion.
#[derive(Default)]
pub(super) struct TikzLayout {
    source: String,
    template: bool,
    revision: u64,
    scan: Option<TikzScan>,
    layout: Option<MeasuredLayout>,
    blocks: Vec<Arc<egui::Galley>>,
    digit: Option<Arc<egui::Galley>>,
    colors: Option<(ThemeColorKey, TikzSyntaxPalette)>,
    #[cfg(test)]
    pub(super) scan_count: usize,
    #[cfg(test)]
    pub(super) layout_count: usize,
}

impl TikzLayout {
    /// Returns the source revision counter incremented whenever analyzed text changes.
    pub(super) fn revision(&self) -> u64 {
        self.revision
    }

    /// Separates code and template revisions even when both contain the same text.
    pub(super) fn select_buffer(&mut self, template: bool) {
        if self.template != template {
            self.template = template;
            self.scan = None;
            self.blocks.clear();
            self.layout = None;
        }
    }

    /// Reuses the scan until the source buffer has different contents.
    pub(super) fn analysis(&mut self, source: &str) -> &TikzScan {
        if self.scan.is_none() || self.source != source {
            let _timer = super::metrics::Stage::start("tikz-scan");
            self.source.clear();
            self.source.push_str(source);
            self.revision = self.revision.wrapping_add(1);
            self.scan = Some(scanner::scan(source));
            self.layout = None;
            #[cfg(test)]
            {
                self.scan_count += 1;
            }
        }
        self.scan.as_ref().expect("analysis initialized")
    }

    /// Resolves syntax colors for the current code surface and accent.
    pub(super) fn palette(
        &mut self,
        tokens: ThemeTokens,
        canvas: CanvasPalette,
    ) -> (ThemeColorKey, TikzSyntaxPalette) {
        let key = ThemeColorKey::from_theme(tokens, canvas);
        if let Some(cached) = self.colors.filter(|(previous, _)| *previous == key) {
            return cached;
        }
        let palette = TikzSyntaxPalette::from_theme(tokens, canvas);
        self.colors = Some((key, palette));
        (key, palette)
    }

    /// Measures a gutter sized to the exact digit count of the highest logical line number.
    pub(super) fn gutter_width(
        &mut self,
        ui: &egui::Ui,
        source: &str,
        font: &FontId,
    ) -> (f32, u32) {
        let count = self.analysis(source).line_starts.len().max(1);
        let digits = (count.ilog10() + 1) as usize;
        let (digit, sample) = ui.fonts_mut(|fonts| {
            let digit = fonts.layout_no_wrap("0".to_owned(), font.clone(), egui::Color32::WHITE);
            let sample =
                fonts.layout_no_wrap("0".repeat(digits), font.clone(), egui::Color32::WHITE);
            (digit, sample)
        });
        self.invalidate_on_font_atlas_change(digit);
        let text_width = sample.size().x.max(
            self.digit
                .as_ref()
                .map_or(0.0, |cached| cached.size().x * digits as f32),
        );
        let width = (text_width + 2.0 * GUTTER_PADDING).ceil();
        (width, count.ilog10())
    }

    /// Lays out the original text with syntax colors, preserving whitespace and wrapping.
    pub(super) fn galley(
        &mut self,
        ui: &egui::Ui,
        source: &str,
        wrap_width: f32,
        font: &FontId,
        colors: (ThemeColorKey, TikzSyntaxPalette),
    ) -> Arc<egui::Galley> {
        self.analysis(source);
        let wrap_width = if wrap_width.is_finite() {
            wrap_width.round()
        } else {
            wrap_width
        };
        let digit = ui.fonts_mut(|fonts| {
            fonts.layout_no_wrap("0".to_owned(), font.clone(), egui::Color32::WHITE)
        });
        self.invalidate_on_font_atlas_change(digit);
        let scale = ui.ctx().pixels_per_point();
        let key = LayoutKey {
            wrap_width: wrap_width.to_bits(),
            scale: scale.to_bits(),
            font: font.clone(),
            extra_line_spacing: ui.spacing().extra_text_line_spacing.to_bits(),
            colors: colors.0,
        };
        if let Some(cached) = self.layout.as_ref().filter(|cached| cached.key == key) {
            return Arc::clone(&cached.galley);
        }
        let _timer = super::metrics::Stage::start("tikz-layout");

        let galley = ui.fonts_mut(|fonts| {
            let line_height = fonts.row_height(font) + f32::from_bits(key.extra_line_spacing);
            let format = |kind| egui::TextFormat {
                font_id: font.clone(),
                color: colors.1.color_for(highlight_role(kind)),
                line_height: Some(line_height),
                ..Default::default()
            };
            let scan = self.scan.as_ref().expect("analysis initialized");
            let mut job = egui::text::LayoutJob {
                text: String::with_capacity(source.len()),
                sections: Vec::with_capacity(scan.spans.len()),
                wrap: egui::text::TextWrapping {
                    max_width: wrap_width,
                    ..Default::default()
                },
                first_row_min_height: line_height,
                keep_trailing_whitespace: true,
                ..Default::default()
            };
            for span in &scan.spans {
                job.append(&source[span.byte_range.clone()], 0.0, format(span.kind));
            }
            if job.sections.is_empty() {
                job.append("", 0.0, format(TikzTokenKind::Plain));
            }
            let wrap = WrapContext {
                source,
                scan,
                lines: 0..scan.line_starts.len(),
                wrap_width,
                font,
                line_height,
                scale,
            };
            if scan.line_starts.len() <= BLOCK_LINES {
                self.blocks.clear();
                let base = fonts.layout_job(job);
                apply_hanging_wrap_indent(fonts, base, &wrap, &format)
            } else {
                layout_blocks(fonts, job, wrap, &format, &mut self.blocks)
            }
        });
        self.layout = Some(MeasuredLayout {
            first_rows: logical_first_rows(&galley),
            galley: Arc::clone(&galley),
            key,
        });
        #[cfg(test)]
        {
            self.layout_count += 1;
        }
        galley
    }

    /// Paints visible logical line numbers and fills the reserved background beneath the text.
    pub(super) fn paint_lines(
        &self,
        painter: &egui::Painter,
        current_line: ShapeIdx,
        gutter: Rect,
        output: &TextEditOutput,
        font: &FontId,
        palette: TikzSyntaxPalette,
    ) {
        let galley = &output.galley;
        if galley.rows.is_empty() {
            return;
        }
        let first_rows = self
            .layout
            .as_ref()
            .filter(|cached| Arc::ptr_eq(&cached.galley.job, &galley.job))
            .map_or_else(
                || Cow::Owned(logical_first_rows(galley)),
                |cached| Cow::Borrowed(cached.first_rows.as_slice()),
            );
        let active_line = output
            .response
            .has_focus()
            .then(|| output.state.cursor.range(galley))
            .flatten()
            .map(|cursor| {
                let row = galley.layout_from_cursor(cursor.primary).row;
                first_rows.partition_point(|&first| first <= row) - 1
            });
        let origin = output.galley_pos.y;
        let row_top = |row: usize| origin + galley.rows[row].rect().top();
        let row_bottom = |row: usize| origin + galley.rows[row].rect().bottom();

        if let Some(line) = active_line {
            let first = first_rows[line];
            let last = first_rows
                .get(line + 1)
                .copied()
                .unwrap_or(galley.rows.len())
                - 1;
            let rect = Rect::from_min_max(
                egui::pos2(gutter.right(), row_top(first)),
                egui::pos2(output.response.rect.right(), row_bottom(last)),
            )
            .intersect(painter.clip_rect());
            if rect.is_positive() {
                painter.set(
                    current_line,
                    egui::Shape::rect_filled(rect, 0.0, palette.current_line_bg),
                );
            }
        }

        let gutter_painter = painter.with_clip_rect(gutter);
        let first_visible = first_rows.partition_point(|&row| row_bottom(row) <= gutter.top());
        for (line, &row) in first_rows.iter().enumerate().skip(first_visible) {
            let top = row_top(row);
            if top >= gutter.bottom() {
                break;
            }
            let color = if active_line == Some(line) {
                palette.gutter_active_text
            } else {
                palette.gutter_text
            };
            gutter_painter.text(
                egui::pos2(
                    gutter.right() - GUTTER_PADDING,
                    (top + row_bottom(row)) * 0.5,
                ),
                Align2::RIGHT_CENTER,
                (line + 1).to_string(),
                font.clone(),
                color,
            );
        }
    }
    fn invalidate_on_font_atlas_change(&mut self, digit: Arc<egui::Galley>) {
        // This small galley uses egui's cache and changes identity when its font atlas is rebuilt.
        if self
            .digit
            .as_ref()
            .is_some_and(|previous| !Arc::ptr_eq(previous, &digit))
        {
            self.layout = None;
            self.blocks.clear();
        }
        self.digit = Some(digit);
    }
}

#[derive(PartialEq)]
struct LayoutKey {
    wrap_width: u32,
    scale: u32,
    font: FontId,
    extra_line_spacing: u32,
    colors: ThemeColorKey,
}

struct MeasuredLayout {
    key: LayoutKey,
    galley: Arc<egui::Galley>,
    first_rows: Vec<usize>,
}

struct WrapContext<'a> {
    lines: std::ops::Range<usize>,
    source: &'a str,
    scan: &'a TikzScan,
    wrap_width: f32,
    font: &'a FontId,
    line_height: f32,
    scale: f32,
}

fn logical_first_rows(galley: &egui::Galley) -> Vec<usize> {
    std::iter::once(0)
        .chain(
            galley
                .rows
                .iter()
                .enumerate()
                .filter(|(_, row)| row.ends_with_newline)
                .map(|(index, _)| index + 1),
        )
        .collect()
}

fn highlight_role(kind: TikzTokenKind) -> TikzHighlightRole {
    match kind {
        TikzTokenKind::Command => TikzHighlightRole::Command,
        TikzTokenKind::Environment => TikzHighlightRole::Environment,
        TikzTokenKind::OptionKey => TikzHighlightRole::OptionKey,
        TikzTokenKind::Number => TikzHighlightRole::Number,
        TikzTokenKind::Comment => TikzHighlightRole::Comment,
        TikzTokenKind::Plain => TikzHighlightRole::Plain,
    }
}

// egui can evict paragraph layouts between edits. Retain only the current
// styled blocks and check their complete formatting after every source scan.
fn layout_blocks(
    fonts: &mut egui::epaint::FontsView<'_>,
    job: egui::text::LayoutJob,
    mut wrap: WrapContext<'_>,
    format: &impl Fn(TikzTokenKind) -> egui::TextFormat,
    blocks: &mut Vec<Arc<egui::Galley>>,
) -> Arc<egui::Galley> {
    let starts = &wrap.scan.line_starts;
    let mut first = 0;
    let mut index = 0;
    while first < starts.len() {
        let mut next = (first + BLOCK_LINES).min(starts.len());
        if next + 1 == starts.len() && starts[next] == wrap.source.len() {
            next += 1;
        }
        let start = starts[first];
        let end = starts.get(next).map_or(job.text.len(), |offset| offset - 1);
        let mut block = egui::text::LayoutJob {
            text: String::with_capacity(end - start),
            wrap: job.wrap.clone(),
            first_row_min_height: job.first_row_min_height,
            keep_trailing_whitespace: true,
            ..Default::default()
        };
        let section = job
            .sections
            .partition_point(|part| part.byte_range.end.0 <= start);
        for part in &job.sections[section..] {
            let range = &part.byte_range;
            if range.start.0 >= end {
                break;
            }
            let slice_start = start.max(range.start.0);
            let slice_end = end.min(range.end.0);
            if slice_start < slice_end {
                block.append(&job.text[slice_start..slice_end], 0.0, part.format.clone());
            }
        }
        let reuse = blocks.get(index).is_some_and(|previous| {
            *previous.job == block && previous.pixels_per_point == wrap.scale
        });
        if !reuse {
            wrap.lines = first..next;
            let base = fonts.layout_job(block);
            let measured = apply_hanging_wrap_indent(fonts, base, &wrap, format);
            if let Some(slot) = blocks.get_mut(index) {
                *slot = measured;
            } else {
                blocks.push(measured);
            }
        }
        first = next;
        index += 1;
    }
    blocks.truncate(index);
    Arc::new(egui::Galley::concat(Arc::new(job), blocks, wrap.scale))
}

fn apply_hanging_wrap_indent(
    fonts: &mut egui::epaint::FontsView<'_>,
    mut galley: Arc<egui::Galley>,
    wrap: &WrapContext<'_>,
    format: &impl Fn(TikzTokenKind) -> egui::TextFormat,
) -> Arc<egui::Galley> {
    if !wrap.wrap_width.is_finite() || galley.rows.len() <= wrap.lines.len() {
        return galley;
    }
    let first_rows = logical_first_rows(&galley);
    if first_rows.len() != wrap.lines.len() {
        return galley;
    }
    let tab_width = fonts
        .layout_no_wrap(
            WRAP_INDENT_TAB.to_owned(),
            wrap.font.clone(),
            egui::Color32::WHITE,
        )
        .size()
        .x;
    if tab_width <= 0.0 {
        return galley;
    }
    let min_continuation_width = (tab_width * 4.0).min(wrap.wrap_width * 0.5).max(1.0);
    let max_indent = (wrap.wrap_width - min_continuation_width).max(0.0);
    if max_indent <= 0.0 {
        return galley;
    }

    let mut new_rows = Vec::with_capacity(galley.rows.len());
    let mut changed = false;

    for (line_idx, &row_start) in first_rows.iter().enumerate() {
        let row_end = first_rows
            .get(line_idx + 1)
            .copied()
            .unwrap_or(galley.rows.len());
        if row_end - row_start <= 1 {
            new_rows.push(galley.rows[row_start].clone());
            continue;
        }

        let line_idx = line_idx + wrap.lines.start;
        let first_row = &galley.rows[row_start];
        let line_byte_start = wrap.scan.line_starts[line_idx];
        let line_byte_end = wrap
            .scan
            .line_starts
            .get(line_idx + 1)
            .map_or(wrap.source.len(), |next| next - 1);
        let line_text = &wrap.source[line_byte_start..line_byte_end];
        let leading_ws = line_text
            .chars()
            .take_while(|ch| matches!(ch, ' ' | '\t'))
            .count();
        let leading_x = if leading_ws < first_row.glyphs.len() {
            first_row.x_offset(egui::text::CharIndex(leading_ws))
        } else {
            0.0
        };
        let indent_x = round_to_pixel((leading_x + tab_width).min(max_indent), wrap.scale);
        let rem_offset = line_text
            .char_indices()
            .nth(first_row.glyphs.len())
            .map_or(line_text.len(), |(offset, _)| offset);
        let rem_byte_start = line_byte_start + rem_offset;
        if indent_x <= 0.0 || rem_byte_start >= line_byte_end {
            new_rows.extend_from_slice(&galley.rows[row_start..row_end]);
            continue;
        }

        let orig_rem_chars: usize = galley.rows[row_start + 1..row_end]
            .iter()
            .map(|row| row.glyphs.len())
            .sum();
        let orig_ends_with_newline = galley.rows[row_end - 1].ends_with_newline;

        let mut sub_job = egui::text::LayoutJob {
            wrap: egui::text::TextWrapping {
                max_width: (wrap.wrap_width - indent_x).max(1.0),
                ..Default::default()
            },
            first_row_min_height: wrap.line_height,
            keep_trailing_whitespace: true,
            ..Default::default()
        };
        let first_span = wrap
            .scan
            .spans
            .partition_point(|span| span.byte_range.end <= rem_byte_start);
        for span in &wrap.scan.spans[first_span..] {
            if span.byte_range.start >= line_byte_end {
                break;
            }
            let start = span.byte_range.start.max(rem_byte_start);
            let end = span.byte_range.end.min(line_byte_end);
            if start < end {
                sub_job.append(&wrap.source[start..end], 0.0, format(span.kind));
            }
        }
        let sub_galley = fonts.layout_job(sub_job);
        let sub_chars: usize = sub_galley.rows.iter().map(|row| row.glyphs.len()).sum();
        if sub_galley.rows.is_empty() || sub_chars != orig_rem_chars {
            new_rows.extend_from_slice(&galley.rows[row_start..row_end]);
            continue;
        }

        changed = true;
        new_rows.push(first_row.clone());
        let last_sub = sub_galley.rows.len() - 1;
        for (sub_index, sub_row) in sub_galley.rows.iter().enumerate() {
            let mut placed = sub_row.clone();
            placed.pos.x = round_to_pixel(placed.pos.x + indent_x, wrap.scale);
            placed.ends_with_newline = sub_index == last_sub && orig_ends_with_newline;
            new_rows.push(placed);
        }
    }

    if !changed {
        return galley;
    }

    let mut cursor_y = 0.0f32;
    let mut rect = Rect::ZERO;
    let mut mesh_bounds = Rect::NOTHING;
    let mut num_vertices = 0usize;
    let mut num_indices = 0usize;
    for placed in &mut new_rows {
        placed.pos.y = cursor_y;
        cursor_y = round_to_pixel(cursor_y + placed.size.y, wrap.scale);
        rect |= placed.rect();
        mesh_bounds |= placed.visuals.mesh_bounds.translate(placed.pos.to_vec2());
        num_vertices += placed.visuals.mesh.vertices.len();
        num_indices += placed.visuals.mesh.indices.len();
    }

    let mutable = Arc::make_mut(&mut galley);
    mutable.rows = new_rows;
    mutable.rect = rect;
    mutable.mesh_bounds = mesh_bounds;
    mutable.num_vertices = num_vertices;
    mutable.num_indices = num_indices;
    galley
}

fn round_to_pixel(value: f32, scale: f32) -> f32 {
    if scale > 0.0 && scale.is_finite() {
        (value * scale).round() / scale
    } else {
        value
    }
}
