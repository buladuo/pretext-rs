use icu_segmenter::GraphemeClusterSegmenter;

use crate::{
    analysis::{
        AnalysisChunk, AnalysisProfile, SegmentBreakKind, WhiteSpaceMode,
        WordBreakMode as AnalysisWordBreakMode, analyze_text, can_continue_keep_all_text_run,
        clear_analysis_caches, ends_with_closing_quote, is_cjk, is_kinsoku_end_char,
        is_kinsoku_start_char, is_left_sticky_punctuation_char, is_numeric_run_segment,
        set_analysis_locale,
    },
    bidi::compute_segment_levels,
    line_break::{
        PreparedLineChunk, count_prepared_lines, measure_prepared_line_geometry,
        normalize_line_start, step_prepared_line_geometry, walk_prepared_lines_raw,
    },
    line_text::{
        LineTextCache, build_line_text_from_range, clear_line_text_caches, get_line_text_cache,
    },
    measurement::{
        BreakableFitMode, EngineProfile, clear_measurement_caches, get_corrected_segment_width,
        get_engine_profile, get_segment_breakable_fit_advances, get_segment_metrics,
        text_may_contain_emoji,
    },
};

#[derive(Clone, Debug, PartialEq)]
pub struct PreparedText {
    pub(crate) widths: Vec<f64>,
    pub(crate) line_end_fit_advances: Vec<f64>,
    pub(crate) line_end_paint_advances: Vec<f64>,
    pub(crate) kinds: Vec<SegmentBreakKind>,
    pub(crate) simple_line_walk_fast_path: bool,
    pub(crate) seg_levels: Option<Vec<i8>>,
    pub(crate) breakable_fit_advances: Vec<Option<Vec<f64>>>,
    pub(crate) discretionary_hyphen_width: f64,
    pub(crate) tab_stop_advance: f64,
    pub(crate) chunks: Vec<PreparedLineChunk>,
    pub(crate) segments: Vec<String>,
}

pub type PreparedTextWithSegments = PreparedText;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LayoutCursor {
    pub segment_index: usize,
    pub grapheme_index: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LayoutResult {
    pub line_count: usize,
    pub height: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LineStats {
    pub line_count: usize,
    pub max_line_width: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LayoutLine {
    pub text: String,
    pub width: f64,
    pub start: LayoutCursor,
    pub end: LayoutCursor,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LayoutLineRange {
    pub width: f64,
    pub start: LayoutCursor,
    pub end: LayoutCursor,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LayoutLinesResult {
    pub line_count: usize,
    pub height: f64,
    pub lines: Vec<LayoutLine>,
}

pub type WordBreakMode = AnalysisWordBreakMode;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PrepareOptions {
    pub white_space: Option<WhiteSpaceMode>,
    pub word_break: Option<WordBreakMode>,
}

#[derive(Clone, Debug)]
struct MeasuredTextUnit {
    text: String,
    start: usize,
}

impl PreparedText {
    pub fn segments(&self) -> &[String] {
        &self.segments
    }

    pub fn kinds(&self) -> &[SegmentBreakKind] {
        &self.kinds
    }

    pub fn widths(&self) -> &[f64] {
        &self.widths
    }

    pub fn breakable_fit_advances(&self) -> &[Option<Vec<f64>>] {
        &self.breakable_fit_advances
    }

    pub fn seg_levels(&self) -> Option<&[i8]> {
        self.seg_levels.as_deref()
    }

    pub fn discretionary_hyphen_width(&self) -> f64 {
        self.discretionary_hyphen_width
    }
}

fn grapheme_segments_with_offsets(text: &str) -> Vec<(String, usize)> {
    let segmenter = GraphemeClusterSegmenter::new();
    let boundaries: Vec<usize> = segmenter.segment_str(text).collect();
    let mut graphemes = Vec::new();
    for window in boundaries.windows(2) {
        let start = window[0];
        let end = window[1];
        graphemes.push((text[start..end].to_string(), start));
    }
    graphemes
}

fn create_empty_prepared() -> PreparedText {
    PreparedText {
        widths: Vec::new(),
        line_end_fit_advances: Vec::new(),
        line_end_paint_advances: Vec::new(),
        kinds: Vec::new(),
        simple_line_walk_fast_path: true,
        seg_levels: None,
        breakable_fit_advances: Vec::new(),
        discretionary_hyphen_width: 0.0,
        tab_stop_advance: 0.0,
        chunks: Vec::new(),
        segments: Vec::new(),
    }
}

fn build_base_cjk_units(seg_text: &str, engine_profile: EngineProfile) -> Vec<MeasuredTextUnit> {
    let mut units = Vec::new();
    let mut unit_parts: Vec<String> = Vec::new();
    let mut unit_start = 0;
    let mut unit_contains_cjk = false;
    let mut unit_ends_with_closing_quote = false;
    let mut unit_is_single_kinsoku_end = false;

    let push_unit = |units: &mut Vec<MeasuredTextUnit>,
                     unit_parts: &mut Vec<String>,
                     unit_start: usize,
                     unit_contains_cjk: &mut bool,
                     unit_ends_with_closing_quote: &mut bool,
                     unit_is_single_kinsoku_end: &mut bool| {
        if unit_parts.is_empty() {
            return;
        }
        units.push(MeasuredTextUnit {
            text: unit_parts.concat(),
            start: unit_start,
        });
        unit_parts.clear();
        *unit_contains_cjk = false;
        *unit_ends_with_closing_quote = false;
        *unit_is_single_kinsoku_end = false;
    };

    for (grapheme, start) in grapheme_segments_with_offsets(seg_text) {
        let grapheme_contains_cjk = is_cjk(&grapheme);

        if unit_parts.is_empty() {
            unit_parts.push(grapheme.clone());
            unit_start = start;
            unit_contains_cjk = grapheme_contains_cjk;
            unit_ends_with_closing_quote = ends_with_closing_quote(&grapheme);
            unit_is_single_kinsoku_end = grapheme.chars().count() == 1
                && grapheme
                    .chars()
                    .next()
                    .map(is_kinsoku_end_char)
                    .unwrap_or(false);
            continue;
        }

        let grapheme_char = grapheme.chars().next().unwrap_or('\0');
        if unit_is_single_kinsoku_end
            || is_kinsoku_start_char(grapheme_char)
            || is_left_sticky_punctuation_char(grapheme_char)
            || (engine_profile.carry_cjk_after_closing_quote
                && grapheme_contains_cjk
                && unit_ends_with_closing_quote)
        {
            unit_parts.push(grapheme.clone());
            unit_contains_cjk |= grapheme_contains_cjk;
            let grapheme_ends_with_closing_quote = ends_with_closing_quote(&grapheme);
            if grapheme.chars().count() == 1 && is_left_sticky_punctuation_char(grapheme_char) {
                unit_ends_with_closing_quote |= grapheme_ends_with_closing_quote;
            } else {
                unit_ends_with_closing_quote = grapheme_ends_with_closing_quote;
            }
            unit_is_single_kinsoku_end = false;
            continue;
        }

        if !unit_contains_cjk && !grapheme_contains_cjk {
            unit_parts.push(grapheme.clone());
            unit_contains_cjk |= grapheme_contains_cjk;
            unit_ends_with_closing_quote = ends_with_closing_quote(&grapheme);
            unit_is_single_kinsoku_end = false;
            continue;
        }

        push_unit(
            &mut units,
            &mut unit_parts,
            unit_start,
            &mut unit_contains_cjk,
            &mut unit_ends_with_closing_quote,
            &mut unit_is_single_kinsoku_end,
        );
        unit_parts.push(grapheme.clone());
        unit_start = start;
        unit_contains_cjk = grapheme_contains_cjk;
        unit_ends_with_closing_quote = ends_with_closing_quote(&grapheme);
        unit_is_single_kinsoku_end = grapheme.chars().count() == 1
            && grapheme
                .chars()
                .next()
                .map(is_kinsoku_end_char)
                .unwrap_or(false);
    }

    push_unit(
        &mut units,
        &mut unit_parts,
        unit_start,
        &mut unit_contains_cjk,
        &mut unit_ends_with_closing_quote,
        &mut unit_is_single_kinsoku_end,
    );

    units
}

fn merge_keep_all_text_units(units: Vec<MeasuredTextUnit>) -> Vec<MeasuredTextUnit> {
    if units.len() <= 1 {
        return units;
    }

    let mut merged = Vec::new();
    let mut current_text_parts = vec![units[0].text.clone()];
    let mut current_start = units[0].start;
    let mut current_contains_cjk = is_cjk(&units[0].text);
    let mut current_can_continue = can_continue_keep_all_text_run(&units[0].text);

    for next in units.into_iter().skip(1) {
        let next_contains_cjk = is_cjk(&next.text);
        let next_can_continue = can_continue_keep_all_text_run(&next.text);
        if current_contains_cjk && current_can_continue {
            current_text_parts.push(next.text);
            current_contains_cjk |= next_contains_cjk;
            current_can_continue = next_can_continue;
            continue;
        }

        merged.push(MeasuredTextUnit {
            text: current_text_parts.concat(),
            start: current_start,
        });
        current_text_parts = vec![next.text];
        current_start = next.start;
        current_contains_cjk = next_contains_cjk;
        current_can_continue = next_can_continue;
    }

    merged.push(MeasuredTextUnit {
        text: current_text_parts.concat(),
        start: current_start,
    });
    merged
}

fn map_analysis_chunks_to_prepared_chunks(
    chunks: &[AnalysisChunk],
    prepared_start_by_analysis_index: &[usize],
    prepared_end_segment_index: usize,
) -> Vec<PreparedLineChunk> {
    let mut prepared_chunks = Vec::with_capacity(chunks.len());
    for chunk in chunks {
        let start_segment_index = prepared_start_by_analysis_index
            .get(chunk.start_segment_index)
            .copied()
            .unwrap_or(prepared_end_segment_index);
        let end_segment_index = prepared_start_by_analysis_index
            .get(chunk.end_segment_index)
            .copied()
            .unwrap_or(prepared_end_segment_index);
        let consumed_end_segment_index = prepared_start_by_analysis_index
            .get(chunk.consumed_end_segment_index)
            .copied()
            .unwrap_or(prepared_end_segment_index);
        prepared_chunks.push(PreparedLineChunk {
            start_segment_index,
            end_segment_index,
            consumed_end_segment_index,
        });
    }
    prepared_chunks
}

fn measure_analysis(
    analysis: &crate::analysis::TextAnalysis,
    font: &str,
    word_break: WordBreakMode,
) -> PreparedText {
    let engine_profile = get_engine_profile();
    let emoji_correction = if text_may_contain_emoji(&analysis.normalized) {
        0.0
    } else {
        0.0
    };
    let mut hyphen_metrics = get_segment_metrics("-", font);
    let discretionary_hyphen_width =
        get_corrected_segment_width("-", &mut hyphen_metrics, emoji_correction);
    let mut space_metrics = get_segment_metrics(" ", font);
    let space_width = get_corrected_segment_width(" ", &mut space_metrics, emoji_correction);
    let tab_stop_advance = space_width * 8.0;

    if analysis.len == 0 {
        return create_empty_prepared();
    }

    let mut widths = Vec::new();
    let mut line_end_fit_advances = Vec::new();
    let mut line_end_paint_advances = Vec::new();
    let mut kinds = Vec::new();
    let mut simple_line_walk_fast_path = analysis.chunks.len() <= 1;
    let mut seg_starts = Vec::new();
    let mut breakable_fit_advances = Vec::new();
    let mut segments = Vec::new();
    let mut prepared_start_by_analysis_index = vec![0; analysis.len];

    let push_measured_segment =
        |text: String,
         width: f64,
         line_end_fit_advance: f64,
         line_end_paint_advance: f64,
         kind: SegmentBreakKind,
         start: usize,
         breakable_fit_advance: Option<Vec<f64>>,
         widths: &mut Vec<f64>,
         line_end_fit_advances: &mut Vec<f64>,
         line_end_paint_advances: &mut Vec<f64>,
         kinds: &mut Vec<SegmentBreakKind>,
         seg_starts: &mut Vec<usize>,
         breakable_fit_advances: &mut Vec<Option<Vec<f64>>>,
         segments: &mut Vec<String>,
         simple_line_walk_fast_path: &mut bool| {
            if !matches!(
                kind,
                SegmentBreakKind::Text | SegmentBreakKind::Space | SegmentBreakKind::ZeroWidthBreak
            ) {
                *simple_line_walk_fast_path = false;
            }
            widths.push(width);
            line_end_fit_advances.push(line_end_fit_advance);
            line_end_paint_advances.push(line_end_paint_advance);
            kinds.push(kind);
            seg_starts.push(start);
            breakable_fit_advances.push(breakable_fit_advance);
            segments.push(text);
        };

    let push_measured_text_segment =
        |text: String,
         kind: SegmentBreakKind,
         start: usize,
         word_like: bool,
         allow_overflow_breaks: bool,
         widths: &mut Vec<f64>,
         line_end_fit_advances: &mut Vec<f64>,
         line_end_paint_advances: &mut Vec<f64>,
         kinds: &mut Vec<SegmentBreakKind>,
         seg_starts: &mut Vec<usize>,
         breakable_fit_advances: &mut Vec<Option<Vec<f64>>>,
         segments: &mut Vec<String>,
         simple_line_walk_fast_path: &mut bool| {
            let mut text_metrics = get_segment_metrics(&text, font);
            let width = get_corrected_segment_width(&text, &mut text_metrics, emoji_correction);
            let line_end_fit_advance = match kind {
                SegmentBreakKind::Space
                | SegmentBreakKind::PreservedSpace
                | SegmentBreakKind::ZeroWidthBreak => 0.0,
                _ => width,
            };
            let line_end_paint_advance = match kind {
                SegmentBreakKind::Space | SegmentBreakKind::ZeroWidthBreak => 0.0,
                _ => width,
            };

            if allow_overflow_breaks && word_like && text.chars().count() > 1 {
                let fit_mode = if is_numeric_run_segment(&text) {
                    BreakableFitMode::PairContext
                } else if engine_profile.prefer_prefix_widths_for_breakable_runs {
                    BreakableFitMode::SegmentPrefixes
                } else {
                    BreakableFitMode::SumGraphemes
                };
                let fit_advances =
                    get_segment_breakable_fit_advances(&text, font, emoji_correction, fit_mode);
                push_measured_segment(
                    text,
                    width,
                    line_end_fit_advance,
                    line_end_paint_advance,
                    kind,
                    start,
                    fit_advances,
                    widths,
                    line_end_fit_advances,
                    line_end_paint_advances,
                    kinds,
                    seg_starts,
                    breakable_fit_advances,
                    segments,
                    simple_line_walk_fast_path,
                );
                return;
            }

            push_measured_segment(
                text,
                width,
                line_end_fit_advance,
                line_end_paint_advance,
                kind,
                start,
                None,
                widths,
                line_end_fit_advances,
                line_end_paint_advances,
                kinds,
                seg_starts,
                breakable_fit_advances,
                segments,
                simple_line_walk_fast_path,
            );
        };

    for mi in 0..analysis.len {
        prepared_start_by_analysis_index[mi] = widths.len();
        let seg_text = &analysis.texts[mi];
        let seg_word_like = analysis.is_word_like[mi];
        let seg_kind = analysis.kinds[mi];
        let seg_start = analysis.starts[mi];

        match seg_kind {
            SegmentBreakKind::SoftHyphen => {
                push_measured_segment(
                    seg_text.clone(),
                    0.0,
                    discretionary_hyphen_width,
                    discretionary_hyphen_width,
                    seg_kind,
                    seg_start,
                    None,
                    &mut widths,
                    &mut line_end_fit_advances,
                    &mut line_end_paint_advances,
                    &mut kinds,
                    &mut seg_starts,
                    &mut breakable_fit_advances,
                    &mut segments,
                    &mut simple_line_walk_fast_path,
                );
                continue;
            }
            SegmentBreakKind::HardBreak | SegmentBreakKind::Tab => {
                push_measured_segment(
                    seg_text.clone(),
                    0.0,
                    0.0,
                    0.0,
                    seg_kind,
                    seg_start,
                    None,
                    &mut widths,
                    &mut line_end_fit_advances,
                    &mut line_end_paint_advances,
                    &mut kinds,
                    &mut seg_starts,
                    &mut breakable_fit_advances,
                    &mut segments,
                    &mut simple_line_walk_fast_path,
                );
                continue;
            }
            _ => {}
        }

        let mut seg_metrics = get_segment_metrics(seg_text, font);
        if seg_kind == SegmentBreakKind::Text && seg_metrics.contains_cjk {
            let base_units = build_base_cjk_units(seg_text, engine_profile);
            let measured_units = if word_break == WordBreakMode::KeepAll {
                merge_keep_all_text_units(base_units)
            } else {
                base_units
            };

            for unit in measured_units {
                let unit_is_cjk = is_cjk(&unit.text);
                push_measured_text_segment(
                    unit.text,
                    SegmentBreakKind::Text,
                    seg_start + unit.start,
                    seg_word_like,
                    word_break == WordBreakMode::KeepAll || !unit_is_cjk,
                    &mut widths,
                    &mut line_end_fit_advances,
                    &mut line_end_paint_advances,
                    &mut kinds,
                    &mut seg_starts,
                    &mut breakable_fit_advances,
                    &mut segments,
                    &mut simple_line_walk_fast_path,
                );
            }
            continue;
        }

        let _ = get_corrected_segment_width(seg_text, &mut seg_metrics, emoji_correction);
        push_measured_text_segment(
            seg_text.clone(),
            seg_kind,
            seg_start,
            seg_word_like,
            true,
            &mut widths,
            &mut line_end_fit_advances,
            &mut line_end_paint_advances,
            &mut kinds,
            &mut seg_starts,
            &mut breakable_fit_advances,
            &mut segments,
            &mut simple_line_walk_fast_path,
        );
    }

    let chunks = map_analysis_chunks_to_prepared_chunks(
        &analysis.chunks,
        &prepared_start_by_analysis_index,
        widths.len(),
    );
    let seg_levels = compute_segment_levels(&analysis.normalized, &seg_starts);

    PreparedText {
        widths,
        line_end_fit_advances,
        line_end_paint_advances,
        kinds,
        simple_line_walk_fast_path,
        seg_levels,
        breakable_fit_advances,
        discretionary_hyphen_width,
        tab_stop_advance,
        chunks,
        segments,
    }
}

fn prepare_internal(text: &str, font: &str, options: Option<PrepareOptions>) -> PreparedText {
    let options = options.unwrap_or_default();
    let word_break = options.word_break.unwrap_or(WordBreakMode::Normal);
    let analysis = analyze_text(
        text,
        AnalysisProfile {
            carry_cjk_after_closing_quote: get_engine_profile().carry_cjk_after_closing_quote,
        },
        options.white_space,
        Some(word_break),
    );
    measure_analysis(&analysis, font, word_break)
}

pub fn prepare(text: &str, font: &str, options: Option<PrepareOptions>) -> PreparedText {
    prepare_internal(text, font, options)
}

pub fn prepare_with_segments(
    text: &str,
    font: &str,
    options: Option<PrepareOptions>,
) -> PreparedTextWithSegments {
    prepare_internal(text, font, options)
}

pub fn layout(prepared: &PreparedText, max_width: f64, line_height: f64) -> LayoutResult {
    let line_count = count_prepared_lines(prepared, max_width);
    LayoutResult {
        line_count,
        height: line_count as f64 * line_height,
    }
}

fn create_layout_line(
    prepared: &PreparedTextWithSegments,
    cache: &mut LineTextCache,
    width: f64,
    start_segment_index: usize,
    start_grapheme_index: usize,
    end_segment_index: usize,
    end_grapheme_index: usize,
) -> LayoutLine {
    LayoutLine {
        text: build_line_text_from_range(
            prepared,
            cache,
            start_segment_index,
            start_grapheme_index,
            end_segment_index,
            end_grapheme_index,
        ),
        width,
        start: LayoutCursor {
            segment_index: start_segment_index,
            grapheme_index: start_grapheme_index,
        },
        end: LayoutCursor {
            segment_index: end_segment_index,
            grapheme_index: end_grapheme_index,
        },
    }
}

fn create_layout_line_range(
    width: f64,
    start_segment_index: usize,
    start_grapheme_index: usize,
    end_segment_index: usize,
    end_grapheme_index: usize,
) -> LayoutLineRange {
    LayoutLineRange {
        width,
        start: LayoutCursor {
            segment_index: start_segment_index,
            grapheme_index: start_grapheme_index,
        },
        end: LayoutCursor {
            segment_index: end_segment_index,
            grapheme_index: end_grapheme_index,
        },
    }
}

pub fn materialize_line_range(
    prepared: &PreparedTextWithSegments,
    line: &LayoutLineRange,
) -> LayoutLine {
    let mut cache = get_line_text_cache(prepared);
    create_layout_line(
        prepared,
        &mut cache,
        line.width,
        line.start.segment_index,
        line.start.grapheme_index,
        line.end.segment_index,
        line.end.grapheme_index,
    )
}

pub fn walk_line_ranges<F>(
    prepared: &PreparedTextWithSegments,
    max_width: f64,
    mut on_line: F,
) -> usize
where
    F: FnMut(LayoutLineRange),
{
    if prepared.widths.is_empty() {
        return 0;
    }

    walk_prepared_lines_raw(
        prepared,
        max_width,
        |width,
         start_segment_index,
         start_grapheme_index,
         end_segment_index,
         end_grapheme_index| {
            on_line(create_layout_line_range(
                width,
                start_segment_index,
                start_grapheme_index,
                end_segment_index,
                end_grapheme_index,
            ));
        },
    )
}

pub fn measure_line_stats(prepared: &PreparedTextWithSegments, max_width: f64) -> LineStats {
    measure_prepared_line_geometry(prepared, max_width)
}

pub fn measure_natural_width(prepared: &PreparedTextWithSegments) -> f64 {
    let mut max_width = 0.0;
    walk_prepared_lines_raw(prepared, f64::INFINITY, |width, _, _, _, _| {
        if width > max_width {
            max_width = width;
        }
    });
    max_width
}

pub fn layout_next_line(
    prepared: &PreparedTextWithSegments,
    start: &LayoutCursor,
    max_width: f64,
) -> Option<LayoutLine> {
    let normalized_start = normalize_line_start(prepared, start)?;
    let mut end = normalized_start;
    let width = step_prepared_line_geometry(prepared, &mut end, max_width)?;
    let mut cache = get_line_text_cache(prepared);
    Some(create_layout_line(
        prepared,
        &mut cache,
        width,
        normalized_start.segment_index,
        normalized_start.grapheme_index,
        end.segment_index,
        end.grapheme_index,
    ))
}

pub fn layout_next_line_range(
    prepared: &PreparedTextWithSegments,
    start: &LayoutCursor,
    max_width: f64,
) -> Option<LayoutLineRange> {
    let normalized_start = normalize_line_start(prepared, start)?;
    let mut end = normalized_start;
    let width = step_prepared_line_geometry(prepared, &mut end, max_width)?;
    Some(create_layout_line_range(
        width,
        normalized_start.segment_index,
        normalized_start.grapheme_index,
        end.segment_index,
        end.grapheme_index,
    ))
}

pub fn layout_with_lines(
    prepared: &PreparedTextWithSegments,
    max_width: f64,
    line_height: f64,
) -> LayoutLinesResult {
    let mut lines = Vec::new();
    if prepared.widths.is_empty() {
        return LayoutLinesResult {
            line_count: 0,
            height: 0.0,
            lines,
        };
    }

    let mut cache = get_line_text_cache(prepared);
    let line_count = walk_prepared_lines_raw(
        prepared,
        max_width,
        |width,
         start_segment_index,
         start_grapheme_index,
         end_segment_index,
         end_grapheme_index| {
            lines.push(create_layout_line(
                prepared,
                &mut cache,
                width,
                start_segment_index,
                start_grapheme_index,
                end_segment_index,
                end_grapheme_index,
            ));
        },
    );

    LayoutLinesResult {
        line_count,
        height: line_count as f64 * line_height,
        lines,
    }
}

pub fn clear_cache() {
    clear_analysis_caches();
    clear_line_text_caches();
    clear_measurement_caches();
}

pub fn set_locale(locale: Option<&str>) {
    set_analysis_locale(locale);
    clear_cache();
}

#[cfg(test)]
mod tests {
    use crate::measurement::segment_graphemes;

    use crate::analysis::{SegmentBreakKind, WhiteSpaceMode};

    use super::{
        LayoutCursor, LayoutLine, LayoutLineRange, PrepareOptions, WordBreakMode, layout,
        layout_next_line, layout_next_line_range, layout_with_lines, materialize_line_range,
        measure_line_stats, measure_natural_width, prepare, prepare_with_segments,
        walk_line_ranges,
    };

    const FONT: &str = "16px Test Sans";
    const LINE_HEIGHT: f64 = 19.0;

    fn slice_prepared_text(
        prepared: &super::PreparedTextWithSegments,
        start: LayoutCursor,
        end: LayoutCursor,
    ) -> String {
        if start.segment_index == end.segment_index {
            let Some(segment) = prepared.segments.get(start.segment_index) else {
                return String::new();
            };
            return segment_graphemes(segment)[start.grapheme_index..end.grapheme_index].concat();
        }

        let mut result = String::new();
        for segment_index in start.segment_index..end.segment_index {
            let Some(segment) = prepared.segments.get(segment_index) else {
                break;
            };
            if segment_index == start.segment_index && start.grapheme_index > 0 {
                result.push_str(&segment_graphemes(segment)[start.grapheme_index..].concat());
            } else {
                result.push_str(segment);
            }
        }

        if end.grapheme_index > 0 {
            if let Some(segment) = prepared.segments.get(end.segment_index) {
                result.push_str(&segment_graphemes(segment)[..end.grapheme_index].concat());
            }
        }

        result
    }

    fn reconstruct_from_line_boundaries(
        prepared: &super::PreparedTextWithSegments,
        lines: &[LayoutLine],
    ) -> String {
        lines
            .iter()
            .map(|line| slice_prepared_text(prepared, line.start, line.end))
            .collect::<String>()
    }

    fn collect_streamed_lines(
        prepared: &super::PreparedTextWithSegments,
        width: f64,
        start: LayoutCursor,
    ) -> Vec<LayoutLine> {
        let mut lines = Vec::new();
        let mut cursor = start;

        while let Some(line) = layout_next_line(prepared, &cursor, width) {
            cursor = line.end;
            lines.push(line);
        }

        lines
    }

    fn collect_streamed_lines_with_widths(
        prepared: &super::PreparedTextWithSegments,
        widths: &[f64],
        start: LayoutCursor,
    ) -> Vec<LayoutLine> {
        let mut lines = Vec::new();
        let mut cursor = start;

        for width in widths {
            let Some(line) = layout_next_line(prepared, &cursor, *width) else {
                break;
            };
            cursor = line.end;
            lines.push(line);
        }

        lines
    }

    fn natural_width(text: &str, options: Option<PrepareOptions>) -> f64 {
        measure_natural_width(&prepare_with_segments(text, FONT, options))
    }

    fn terminal_cursor(prepared: &super::PreparedTextWithSegments) -> LayoutCursor {
        LayoutCursor {
            segment_index: prepared.segments.len(),
            grapheme_index: 0,
        }
    }

    #[test]
    fn prepare_collapses_whitespace() {
        let prepared = prepare_with_segments("  Hello\t \n  World  ", FONT, None);
        assert_eq!(prepared.segments, vec!["Hello", " ", "World"]);
    }

    #[test]
    fn pre_wrap_preserves_spaces_and_breaks() {
        let prepared = prepare_with_segments(
            "Hello\nWorld",
            FONT,
            Some(PrepareOptions {
                white_space: Some(WhiteSpaceMode::PreWrap),
                word_break: None,
            }),
        );
        assert_eq!(
            prepared.kinds,
            vec![
                SegmentBreakKind::Text,
                SegmentBreakKind::HardBreak,
                SegmentBreakKind::Text
            ]
        );
    }

    #[test]
    fn layout_empty_is_zero() {
        let prepared = prepare("   ", FONT, None);
        assert_eq!(
            layout(&prepared, 200.0, LINE_HEIGHT),
            super::LayoutResult {
                line_count: 0,
                height: 0.0
            }
        );
    }

    #[test]
    fn materialized_line_matches_streamed_range() {
        let prepared = prepare_with_segments("Alpha beta gamma", FONT, None);
        let line = layout_next_line_range(&prepared, &LayoutCursor::default(), 80.0).expect("line");
        let materialized = materialize_line_range(&prepared, &line);
        assert!(!materialized.text.is_empty());
    }

    #[test]
    fn natural_width_is_positive_for_visible_text() {
        let prepared = prepare_with_segments("hello world", FONT, None);
        assert!(measure_natural_width(&prepared) > 0.0);
    }

    #[test]
    fn layout_with_lines_reconstructs_text() {
        let prepared = prepare_with_segments("Alpha beta gamma", FONT, None);
        let result = layout_with_lines(&prepared, 60.0, LINE_HEIGHT);
        assert!(!result.lines.is_empty());
        assert_eq!(
            result
                .lines
                .iter()
                .map(|line| line.text.clone())
                .collect::<String>(),
            "Alpha beta gamma"
        );
    }

    #[test]
    fn applies_cjk_and_hangul_punctuation_attachment_rules() {
        assert_eq!(
            prepare_with_segments("中文，测试。", FONT, None).segments,
            vec!["中", "文，", "测", "试。"]
        );
        assert_eq!(
            prepare_with_segments("테스트입니다.", FONT, None)
                .segments
                .last()
                .map(String::as_str),
            Some("다.")
        );
    }

    #[test]
    fn treats_hangul_compatibility_jamo_as_cjk_break_units() {
        let prepared = prepare_with_segments("ㅋㅋㅋ 진짜", FONT, None);
        assert_eq!(prepared.segments, vec!["ㅋ", "ㅋ", "ㅋ", " ", "진", "짜"]);

        let width = natural_width("ㅋㅋ", None) + 0.1;
        let lines = layout_with_lines(&prepared, width, LINE_HEIGHT);
        assert_eq!(
            lines
                .lines
                .iter()
                .map(|line| line.text.clone())
                .collect::<Vec<_>>(),
            vec!["ㅋㅋ", "ㅋ ", "진짜"]
        );
        assert_eq!(
            layout(&prepared, width, LINE_HEIGHT),
            super::LayoutResult {
                line_count: 3,
                height: LINE_HEIGHT * 3.0,
            }
        );
    }

    #[test]
    fn carries_trailing_cjk_opening_punctuation_forward() {
        let prepared = prepare_with_segments("作者はさつき、「下人", FONT, None);
        assert_eq!(
            prepared.segments,
            vec!["作", "者", "は", "さ", "つ", "き、", "「下", "人"]
        );
    }

    #[test]
    fn keeps_opening_brackets_after_cjk_attached_to_following_annotation_text() {
        assert_eq!(
            prepare_with_segments("서울(Seoul)과", FONT, None).segments,
            vec!["서", "울", "(Seoul)", "과"]
        );
        assert_eq!(
            prepare_with_segments("東京(Tokyo)と", FONT, None).segments,
            vec!["東", "京", "(Tokyo)", "と"]
        );
        assert_eq!(
            prepare_with_segments("北京(Beijing)和", FONT, None).segments,
            vec!["北", "京", "(Beijing)", "和"]
        );
        assert_eq!(
            prepare_with_segments("참조[1]와", FONT, None).segments,
            vec!["참", "조", "[1]", "와"]
        );
        assert_eq!(
            prepare_with_segments("AB(CD)", FONT, None).segments,
            vec!["AB(", "CD)"]
        );
    }

    #[test]
    fn keep_all_keeps_non_cjk_glue_connected_runs_intact_before_cjk_text() {
        let prepared = prepare_with_segments(
            "foo\u{00A0}世界",
            FONT,
            Some(PrepareOptions {
                white_space: None,
                word_break: Some(WordBreakMode::KeepAll),
            }),
        );
        assert_eq!(prepared.segments, vec!["foo\u{00A0}", "世界"]);
    }

    #[test]
    fn treats_zero_width_spaces_as_explicit_break_opportunities() {
        let prepared = prepare_with_segments("alpha\u{200B}beta", FONT, None);
        assert_eq!(prepared.segments, vec!["alpha", "\u{200B}", "beta"]);
        assert_eq!(
            prepared.kinds,
            vec![
                SegmentBreakKind::Text,
                SegmentBreakKind::ZeroWidthBreak,
                SegmentBreakKind::Text
            ]
        );
        let alpha_width = prepared.widths[0];
        assert_eq!(
            layout(&prepared, alpha_width + 0.1, LINE_HEIGHT).line_count,
            2
        );
    }

    #[test]
    fn treats_soft_hyphens_as_discretionary_break_points() {
        let prepared = prepare_with_segments("trans\u{00AD}atlantic", FONT, None);
        assert_eq!(prepared.segments, vec!["trans", "\u{00AD}", "atlantic"]);
        assert_eq!(
            prepared.kinds,
            vec![
                SegmentBreakKind::Text,
                SegmentBreakKind::SoftHyphen,
                SegmentBreakKind::Text
            ]
        );

        let wide = layout_with_lines(&prepared, 200.0, LINE_HEIGHT);
        assert_eq!(wide.line_count, 1);
        assert_eq!(
            wide.lines
                .iter()
                .map(|line| line.text.clone())
                .collect::<Vec<_>>(),
            vec!["transatlantic"]
        );
    }

    #[test]
    fn trailing_whitespace_hangs_past_line_edge() {
        let prepared = prepare_with_segments("Hello ", FONT, None);
        let width_of_hello = prepared.widths[0];
        assert_eq!(layout(&prepared, width_of_hello, LINE_HEIGHT).line_count, 1);

        let with_lines = layout_with_lines(&prepared, width_of_hello, LINE_HEIGHT);
        assert_eq!(with_lines.line_count, 1);
        assert_eq!(with_lines.lines[0].text, "Hello");
        assert_eq!(with_lines.lines[0].width, width_of_hello);
    }

    #[test]
    fn pre_wrap_treats_hard_breaks_as_forced_line_boundaries() {
        let prepared = prepare_with_segments(
            "a\nb",
            FONT,
            Some(PrepareOptions {
                white_space: Some(WhiteSpaceMode::PreWrap),
                word_break: None,
            }),
        );
        let lines = layout_with_lines(&prepared, 200.0, LINE_HEIGHT);
        assert_eq!(
            lines
                .lines
                .iter()
                .map(|line| line.text.clone())
                .collect::<Vec<_>>(),
            vec!["a", "b"]
        );
        assert_eq!(layout(&prepared, 200.0, LINE_HEIGHT).line_count, 2);
    }

    #[test]
    fn pre_wrap_treats_tabs_as_hanging_whitespace() {
        let prepared = prepare_with_segments(
            "a\tb",
            FONT,
            Some(PrepareOptions {
                white_space: Some(WhiteSpaceMode::PreWrap),
                word_break: None,
            }),
        );
        let prefix_width = prepared.widths[0];
        let tab_advance = prepared.tab_stop_advance - (prefix_width % prepared.tab_stop_advance);
        let width = prefix_width + tab_advance + prepared.widths[2] - 0.1;
        let lines = layout_with_lines(&prepared, width, LINE_HEIGHT);
        assert_eq!(
            lines
                .lines
                .iter()
                .map(|line| line.text.clone())
                .collect::<Vec<_>>(),
            vec!["a\t", "b"]
        );
    }

    #[test]
    fn pure_ltr_text_skips_rich_bidi_metadata() {
        assert_eq!(
            prepare_with_segments("hello world", FONT, None).seg_levels,
            None
        );
    }

    #[test]
    fn rich_bidi_metadata_uses_first_strong_character_for_paragraph_direction() {
        let ltr_first = prepare_with_segments("one اثنان three", FONT, None);
        let ltr_non_space_levels = ltr_first
            .segments
            .iter()
            .zip(ltr_first.seg_levels.as_deref().unwrap_or(&[]).iter())
            .filter_map(|(text, level)| {
                (!text.trim().is_empty()).then_some((text.as_str(), *level))
            })
            .collect::<Vec<_>>();
        assert_eq!(
            ltr_non_space_levels,
            vec![("one", 0), ("اثنان", 1), ("three", 0)]
        );

        let rtl_first = prepare_with_segments("123 واحد three", FONT, None);
        let rtl_non_space_levels = rtl_first
            .segments
            .iter()
            .zip(rtl_first.seg_levels.as_deref().unwrap_or(&[]).iter())
            .filter_map(|(text, level)| {
                (!text.trim().is_empty()).then_some((text.as_str(), *level))
            })
            .collect::<Vec<_>>();
        assert_eq!(
            rtl_non_space_levels,
            vec![("123", 2), ("واحد", 1), ("three", 2)]
        );
    }

    #[test]
    fn keep_all_suppresses_cjk_intra_word_breaks_after_existing_line_content() {
        let text = "A 中文测试";
        let normal = prepare_with_segments(text, FONT, None);
        let keep_all = prepare_with_segments(
            text,
            FONT,
            Some(PrepareOptions {
                white_space: None,
                word_break: Some(WordBreakMode::KeepAll),
            }),
        );
        let width = 32.1;

        assert_eq!(
            layout_with_lines(&normal, width, LINE_HEIGHT).lines[0].text,
            "A 中"
        );
        assert_eq!(
            layout_with_lines(&keep_all, width, LINE_HEIGHT).lines[0].text,
            "A "
        );
        assert!(
            layout(&keep_all, width, LINE_HEIGHT).line_count
                >= layout(&normal, width, LINE_HEIGHT).line_count
        );
    }

    #[test]
    fn layout_next_line_reproduces_layout_with_lines_exactly() {
        let prepared = prepare_with_segments(
            "foo trans\u{00AD}atlantic said \"hello\" to 世界 and waved.",
            FONT,
            None,
        );
        let width = 90.0;
        let expected = layout_with_lines(&prepared, width, LINE_HEIGHT);
        let actual = collect_streamed_lines(&prepared, width, LayoutCursor::default());
        assert_eq!(actual, expected.lines);
    }

    #[test]
    fn mixed_script_canary_keeps_layout_with_lines_and_layout_next_line_aligned() {
        let prepared = prepare_with_segments("Hello 世界 مرحبا 🌍 test", FONT, None);
        let width = 80.0;
        let expected = layout_with_lines(&prepared, width, LINE_HEIGHT);
        let actual = collect_streamed_lines(&prepared, width, LayoutCursor::default());
        assert_eq!(actual, expected.lines);
    }

    #[test]
    fn chunked_batch_line_walking_normalizes_spaces_after_zero_width_breaks_like_streaming() {
        let prepared = prepare_with_segments("x\u{00AD} A\u{200B} B", FONT, None);
        let width = natural_width("x A", None) + 0.1;
        let batched = layout_with_lines(&prepared, width, LINE_HEIGHT);

        assert_eq!(
            batched
                .lines
                .iter()
                .map(|line| line.text.clone())
                .collect::<Vec<_>>(),
            vec!["x A\u{200B}", "B"]
        );
        assert_eq!(
            collect_streamed_lines(&prepared, width, LayoutCursor::default()),
            batched.lines
        );
        assert_eq!(
            layout(&prepared, width, LINE_HEIGHT).line_count,
            batched.line_count
        );
    }

    #[test]
    fn rich_line_boundary_cursors_reconstruct_normalized_source_text_exactly() {
        let cases = [
            "a b c",
            "  Hello\t \n  World  ",
            "foo trans\u{00AD}atlantic said \"hello\" to 世界 and waved.",
            "According to محمد الأحمد, the results improved.",
            "see https://example.com/reports/q3?lang=ar&mode=full now",
            "alpha\u{200B}beta gamma",
        ];
        let widths = [40.0, 80.0, 120.0, 200.0];

        for text in cases {
            let prepared = prepare_with_segments(text, FONT, None);
            let expected = prepared.segments.join("");

            for width in widths {
                let batched = layout_with_lines(&prepared, width, LINE_HEIGHT);
                let streamed = collect_streamed_lines(&prepared, width, LayoutCursor::default());

                assert_eq!(
                    reconstruct_from_line_boundaries(&prepared, &batched.lines),
                    expected
                );
                assert_eq!(
                    reconstruct_from_line_boundaries(&prepared, &streamed),
                    expected
                );

                let mut walked_ranges: Vec<LayoutLineRange> = Vec::new();
                walk_line_ranges(&prepared, width, |line| walked_ranges.push(line));
                let walked_lines = walked_ranges
                    .iter()
                    .map(|line| materialize_line_range(&prepared, line))
                    .collect::<Vec<_>>();
                assert_eq!(
                    reconstruct_from_line_boundaries(&prepared, &walked_lines),
                    expected
                );
            }
        }
    }

    #[test]
    fn soft_hyphen_round_trip_uses_source_slices_instead_of_rendered_line_text() {
        let prepared = prepare_with_segments("foo trans\u{00AD}atlantic", FONT, None);
        let width = 82.0;
        let result = layout_with_lines(&prepared, width, LINE_HEIGHT);

        assert_eq!(
            result
                .lines
                .iter()
                .map(|line| line.text.clone())
                .collect::<String>(),
            "foo trans-atlantic"
        );
        assert_eq!(
            reconstruct_from_line_boundaries(&prepared, &result.lines),
            "foo trans\u{00AD}atlantic"
        );
    }

    #[test]
    fn pre_wrap_soft_hyphen_does_not_preempt_a_closer_preserved_space_break() {
        let options = Some(PrepareOptions {
            white_space: Some(WhiteSpaceMode::PreWrap),
            word_break: None,
        });
        let prepared = prepare_with_segments("A\nbا \u{00AD}b، b", FONT, options);
        let width = natural_width("bا b، ", options) + 0.1;
        let expected = layout_with_lines(&prepared, width, LINE_HEIGHT);

        assert_eq!(
            expected
                .lines
                .iter()
                .map(|line| line.text.clone())
                .collect::<Vec<_>>(),
            vec!["A", "bا b، ", "b"]
        );
        assert_eq!(
            collect_streamed_lines(&prepared, width, LayoutCursor::default()),
            expected.lines
        );
        assert_eq!(
            layout(&prepared, width, LINE_HEIGHT).line_count,
            expected.line_count
        );
    }

    #[test]
    fn walk_line_ranges_reproduces_layout_with_lines_geometry_without_materializing_text() {
        let prepared = prepare_with_segments(
            "foo trans\u{00AD}atlantic said \"hello\" to 世界 and waved.",
            FONT,
            None,
        );
        let width = 90.0;
        let expected = layout_with_lines(&prepared, width, LINE_HEIGHT);
        let mut actual = Vec::new();

        let line_count = walk_line_ranges(&prepared, width, |line| actual.push(line));
        assert_eq!(line_count, expected.line_count);
        assert_eq!(
            actual,
            expected
                .lines
                .iter()
                .map(|line| LayoutLineRange {
                    width: line.width,
                    start: line.start,
                    end: line.end,
                })
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn measure_line_stats_matches_walked_line_count_and_widest_line() {
        let prepared = prepare_with_segments(
            "foo trans\u{00AD}atlantic said \"hello\" to 世界 and waved.",
            FONT,
            None,
        );
        let width = 90.0;
        let mut walked_line_count = 0usize;
        let mut walked_max_line_width: f64 = 0.0;

        walk_line_ranges(&prepared, width, |line| {
            walked_line_count += 1;
            walked_max_line_width = walked_max_line_width.max(line.width);
        });

        assert_eq!(
            measure_line_stats(&prepared, width),
            super::LineStats {
                line_count: walked_line_count,
                max_line_width: walked_max_line_width,
            }
        );
    }

    #[test]
    fn layout_next_line_variable_width_streaming_stays_contiguous_and_reconstructs_text() {
        let prepared = prepare_with_segments(
            "foo trans\u{00AD}atlantic said \"hello\" to 世界 and waved. According to محمد الأحمد, alpha\u{200B}beta 🚀",
            FONT,
            None,
        );
        let widths = [
            140.0, 72.0, 108.0, 64.0, 160.0, 84.0, 116.0, 70.0, 180.0, 92.0, 128.0, 76.0,
        ];
        let lines = collect_streamed_lines_with_widths(&prepared, &widths, LayoutCursor::default());
        let expected = prepared.segments.join("");

        assert!(!lines.is_empty());
        assert_eq!(lines[0].start, LayoutCursor::default());
        for window in lines.windows(2) {
            assert_eq!(window[0].end, window[1].start);
        }
        assert_eq!(
            lines.last().map(|line| line.end),
            Some(terminal_cursor(&prepared))
        );
        assert_eq!(
            reconstruct_from_line_boundaries(&prepared, &lines),
            expected
        );
        assert_eq!(
            layout_next_line(&prepared, &terminal_cursor(&prepared), 76.0),
            None
        );
    }
}
