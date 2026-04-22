pub mod analysis;
pub mod bidi;
pub mod diagnostic_utils;
pub mod layout;
pub mod line_break;
pub mod line_text;
pub mod measurement;
pub mod navigation_state;
pub mod rich_inline;
pub mod test_data;

pub use analysis::{SegmentBreakKind, WhiteSpaceMode};
pub use layout::{
    LayoutCursor, LayoutLine, LayoutLineRange, LayoutLinesResult, LayoutResult, LineStats,
    PrepareOptions, PreparedText, PreparedTextWithSegments, WordBreakMode, clear_cache, layout,
    layout_next_line, layout_next_line_range, layout_with_lines, materialize_line_range,
    measure_line_stats, measure_natural_width, prepare, prepare_with_segments, set_locale,
    walk_line_ranges,
};
pub use measurement::{
    EngineProfile, HeuristicTextMeasurer, SegmentMetrics, TextMeasurer, set_text_measurer,
};
pub use navigation_state::{
    NavigationPhase, NavigationPhaseState, build_navigation_phase_hash,
    build_navigation_report_hash, read_navigation_phase_state, read_navigation_report_text,
};
pub use rich_inline::{
    PreparedRichInline, RichInlineBreak, RichInlineCursor, RichInlineFragment,
    RichInlineFragmentRange, RichInlineItem, RichInlineLine, RichInlineLineRange, RichInlineStats,
    layout_next_rich_inline_line_range, materialize_rich_inline_line_range,
    measure_rich_inline_stats, prepare_rich_inline, walk_rich_inline_line_ranges,
};

#[cfg(test)]
mod tests {
    use crate::{layout, prepare};

    #[test]
    fn smoke_layout_runs() {
        let prepared = prepare("Hello pretext-rs", "16px Test Sans", None);
        let result = layout(&prepared, 320.0, 20.0);
        assert_eq!(result.line_count, 1);
        assert_eq!(result.height, 20.0);
    }
}
