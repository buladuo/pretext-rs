use crate::{
    layout::{
        LayoutCursor, PreparedTextWithSegments, measure_natural_width, prepare_with_segments,
    },
    line_break::step_prepared_line_geometry,
    line_text::{build_line_text_from_range, get_line_text_cache},
};

#[derive(Clone, Debug, PartialEq)]
pub struct RichInlineItem {
    pub text: String,
    pub font: String,
    pub break_behavior: RichInlineBreak,
    pub extra_width: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RichInlineBreak {
    #[default]
    Normal,
    Never,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PreparedRichInline {
    items: Vec<PreparedRichInlineItem>,
    items_by_source_item_index: Vec<Option<usize>>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RichInlineCursor {
    pub item_index: usize,
    pub segment_index: usize,
    pub grapheme_index: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RichInlineFragment {
    pub item_index: usize,
    pub text: String,
    pub gap_before: f64,
    pub occupied_width: f64,
    pub start: LayoutCursor,
    pub end: LayoutCursor,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RichInlineFragmentRange {
    pub item_index: usize,
    pub gap_before: f64,
    pub occupied_width: f64,
    pub start: LayoutCursor,
    pub end: LayoutCursor,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RichInlineLine {
    pub fragments: Vec<RichInlineFragment>,
    pub width: f64,
    pub end: RichInlineCursor,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RichInlineLineRange {
    pub fragments: Vec<RichInlineFragmentRange>,
    pub width: f64,
    pub end: RichInlineCursor,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RichInlineStats {
    pub line_count: usize,
    pub max_line_width: f64,
}

#[derive(Clone, Debug, PartialEq)]
struct PreparedRichInlineItem {
    break_behavior: RichInlineBreak,
    end_grapheme_index: usize,
    end_segment_index: usize,
    extra_width: f64,
    gap_before: f64,
    natural_width: f64,
    prepared: PreparedTextWithSegments,
    source_item_index: usize,
}

const EMPTY_LAYOUT_CURSOR: LayoutCursor = LayoutCursor {
    segment_index: 0,
    grapheme_index: 0,
};

fn is_collapsible_boundary_char(ch: char) -> bool {
    matches!(ch, ' ' | '\t' | '\n' | '\u{000C}' | '\r')
}

fn trim_collapsible_boundaries(text: &str) -> (bool, String, bool) {
    let has_leading = text
        .chars()
        .next()
        .map(is_collapsible_boundary_char)
        .unwrap_or(false);
    let has_trailing = text
        .chars()
        .next_back()
        .map(is_collapsible_boundary_char)
        .unwrap_or(false);
    let trimmed = text.trim_matches(is_collapsible_boundary_char).to_string();
    (has_leading, trimmed, has_trailing)
}

fn clone_cursor(cursor: &LayoutCursor) -> LayoutCursor {
    *cursor
}

fn is_line_start_cursor(cursor: &LayoutCursor) -> bool {
    cursor.segment_index == 0 && cursor.grapheme_index == 0
}

fn get_collapsed_space_width(font: &str) -> f64 {
    let joined_width = measure_natural_width(&prepare_with_segments("A A", font, None));
    let compact_width = measure_natural_width(&prepare_with_segments("AA", font, None));
    (joined_width - compact_width).max(0.0)
}

fn prepare_whole_item_line(prepared: &PreparedTextWithSegments) -> Option<(usize, usize, f64)> {
    let mut end = LayoutCursor::default();
    let width = step_prepared_line_geometry(prepared, &mut end, f64::INFINITY)?;
    Some((end.segment_index, end.grapheme_index, width))
}

fn ends_inside_first_segment(segment_index: usize, grapheme_index: usize) -> bool {
    segment_index == 0 && grapheme_index > 0
}

pub fn prepare_rich_inline(items: &[RichInlineItem]) -> PreparedRichInline {
    let mut prepared_items = Vec::new();
    let mut items_by_source_item_index = vec![None; items.len()];
    let mut pending_gap_width = 0.0;

    for (index, item) in items.iter().enumerate() {
        let (has_leading_whitespace, trimmed_text, has_trailing_whitespace) =
            trim_collapsible_boundaries(&item.text);

        if trimmed_text.is_empty() {
            if item.text.chars().any(is_collapsible_boundary_char) && pending_gap_width == 0.0 {
                pending_gap_width = get_collapsed_space_width(&item.font);
            }
            continue;
        }

        let gap_before = if pending_gap_width > 0.0 {
            pending_gap_width
        } else if has_leading_whitespace {
            get_collapsed_space_width(&item.font)
        } else {
            0.0
        };

        let prepared = prepare_with_segments(&trimmed_text, &item.font, None);
        let Some((end_segment_index, end_grapheme_index, width)) =
            prepare_whole_item_line(&prepared)
        else {
            pending_gap_width = if has_trailing_whitespace {
                get_collapsed_space_width(&item.font)
            } else {
                0.0
            };
            continue;
        };

        let prepared_item = PreparedRichInlineItem {
            break_behavior: item.break_behavior,
            end_grapheme_index,
            end_segment_index,
            extra_width: item.extra_width,
            gap_before,
            natural_width: width,
            prepared,
            source_item_index: index,
        };
        prepared_items.push(prepared_item);
        items_by_source_item_index[index] = Some(prepared_items.len() - 1);

        pending_gap_width = if has_trailing_whitespace {
            get_collapsed_space_width(&item.font)
        } else {
            0.0
        };
    }

    PreparedRichInline {
        items: prepared_items,
        items_by_source_item_index,
    }
}

fn step_rich_inline_line<F>(
    flow: &PreparedRichInline,
    max_width: f64,
    cursor: &mut RichInlineCursor,
    mut collect_fragment: Option<&mut F>,
) -> Option<f64>
where
    F: FnMut(&PreparedRichInlineItem, f64, f64, LayoutCursor, LayoutCursor),
{
    if flow.items.is_empty() || cursor.item_index >= flow.items.len() {
        return None;
    }

    let safe_width = max_width.max(1.0);
    let mut line_width = 0.0;
    let mut remaining_width = safe_width;
    let mut item_index = cursor.item_index;
    let mut text_cursor = LayoutCursor {
        segment_index: cursor.segment_index,
        grapheme_index: cursor.grapheme_index,
    };

    'line_loop: while item_index < flow.items.len() {
        let item = &flow.items[item_index];
        if !is_line_start_cursor(&text_cursor)
            && text_cursor.segment_index == item.end_segment_index
            && text_cursor.grapheme_index == item.end_grapheme_index
        {
            item_index += 1;
            text_cursor = LayoutCursor::default();
            continue;
        }

        let gap_before = if line_width == 0.0 {
            0.0
        } else {
            item.gap_before
        };
        let at_item_start = is_line_start_cursor(&text_cursor);

        if item.break_behavior == RichInlineBreak::Never {
            if !at_item_start {
                item_index += 1;
                text_cursor = LayoutCursor::default();
                continue;
            }

            let occupied_width = item.natural_width + item.extra_width;
            let total_width = gap_before + occupied_width;
            if line_width > 0.0 && total_width > remaining_width {
                break 'line_loop;
            }

            if let Some(ref mut collector) = collect_fragment {
                collector(
                    item,
                    gap_before,
                    occupied_width,
                    clone_cursor(&EMPTY_LAYOUT_CURSOR),
                    LayoutCursor {
                        segment_index: item.end_segment_index,
                        grapheme_index: item.end_grapheme_index,
                    },
                );
            }
            line_width += total_width;
            remaining_width = (safe_width - line_width).max(0.0);
            item_index += 1;
            text_cursor = LayoutCursor::default();
            continue;
        }

        let reserved_width = gap_before + item.extra_width;
        if line_width > 0.0 && reserved_width >= remaining_width {
            break 'line_loop;
        }

        if at_item_start {
            let total_width = reserved_width + item.natural_width;
            if total_width <= remaining_width {
                if let Some(ref mut collector) = collect_fragment {
                    collector(
                        item,
                        gap_before,
                        item.natural_width + item.extra_width,
                        clone_cursor(&EMPTY_LAYOUT_CURSOR),
                        LayoutCursor {
                            segment_index: item.end_segment_index,
                            grapheme_index: item.end_grapheme_index,
                        },
                    );
                }
                line_width += total_width;
                remaining_width = (safe_width - line_width).max(0.0);
                item_index += 1;
                text_cursor = LayoutCursor::default();
                continue;
            }
        }

        let available_width = (remaining_width - reserved_width).max(1.0);
        let mut line_end = text_cursor;
        let Some(line_width_for_item) =
            step_prepared_line_geometry(&item.prepared, &mut line_end, available_width)
        else {
            item_index += 1;
            text_cursor = LayoutCursor::default();
            continue;
        };
        if text_cursor == line_end {
            item_index += 1;
            text_cursor = LayoutCursor::default();
            continue;
        }

        if line_width > 0.0
            && at_item_start
            && gap_before > 0.0
            && ends_inside_first_segment(line_end.segment_index, line_end.grapheme_index)
        {
            let mut fresh_line_end = LayoutCursor::default();
            if let Some(fresh_line_width) = step_prepared_line_geometry(
                &item.prepared,
                &mut fresh_line_end,
                (safe_width - item.extra_width).max(1.0),
            ) {
                let better_end = fresh_line_end.segment_index > line_end.segment_index
                    || (fresh_line_end.segment_index == line_end.segment_index
                        && fresh_line_end.grapheme_index > line_end.grapheme_index);
                if fresh_line_width >= line_width_for_item && better_end {
                    break 'line_loop;
                }
            }
        }

        if let Some(ref mut collector) = collect_fragment {
            collector(
                item,
                gap_before,
                line_width_for_item + item.extra_width,
                clone_cursor(&text_cursor),
                line_end,
            );
        }

        line_width += gap_before + line_width_for_item + item.extra_width;
        remaining_width = (safe_width - line_width).max(0.0);

        if line_end.segment_index == item.end_segment_index
            && line_end.grapheme_index == item.end_grapheme_index
        {
            item_index += 1;
            text_cursor = LayoutCursor::default();
            continue;
        }

        text_cursor = line_end;
        break;
    }

    if line_width == 0.0 {
        return None;
    }

    cursor.item_index = item_index;
    cursor.segment_index = text_cursor.segment_index;
    cursor.grapheme_index = text_cursor.grapheme_index;
    Some(line_width)
}

pub fn layout_next_rich_inline_line_range(
    prepared: &PreparedRichInline,
    max_width: f64,
    start: Option<RichInlineCursor>,
) -> Option<RichInlineLineRange> {
    let start = start.unwrap_or_default();
    let mut end = start;
    let mut fragments = Vec::new();
    let width = step_rich_inline_line(
        prepared,
        max_width,
        &mut end,
        Some(
            &mut |item, gap_before, occupied_width, fragment_start, fragment_end| {
                fragments.push(RichInlineFragmentRange {
                    item_index: item.source_item_index,
                    gap_before,
                    occupied_width,
                    start: fragment_start,
                    end: fragment_end,
                });
            },
        ),
    )?;

    Some(RichInlineLineRange {
        fragments,
        width,
        end,
    })
}

fn materialize_fragment_text(
    item: &PreparedRichInlineItem,
    fragment: &RichInlineFragmentRange,
) -> String {
    let mut cache = get_line_text_cache(&item.prepared);
    build_line_text_from_range(
        &item.prepared,
        &mut cache,
        fragment.start.segment_index,
        fragment.start.grapheme_index,
        fragment.end.segment_index,
        fragment.end.grapheme_index,
    )
}

pub fn materialize_rich_inline_line_range(
    prepared: &PreparedRichInline,
    line: &RichInlineLineRange,
) -> RichInlineLine {
    let mut fragments = Vec::new();
    for fragment in &line.fragments {
        let item_index = prepared.items_by_source_item_index[fragment.item_index]
            .expect("missing rich-inline item");
        let item = &prepared.items[item_index];
        fragments.push(RichInlineFragment {
            item_index: fragment.item_index,
            text: materialize_fragment_text(item, fragment),
            gap_before: fragment.gap_before,
            occupied_width: fragment.occupied_width,
            start: fragment.start,
            end: fragment.end,
        });
    }

    RichInlineLine {
        fragments,
        width: line.width,
        end: line.end,
    }
}

pub fn walk_rich_inline_line_ranges<F>(
    prepared: &PreparedRichInline,
    max_width: f64,
    mut on_line: F,
) -> usize
where
    F: FnMut(RichInlineLineRange),
{
    let mut line_count = 0;
    let mut cursor = RichInlineCursor::default();

    while let Some(line) = layout_next_rich_inline_line_range(prepared, max_width, Some(cursor)) {
        on_line(line.clone());
        line_count += 1;
        cursor = line.end;
    }

    line_count
}

pub fn measure_rich_inline_stats(prepared: &PreparedRichInline, max_width: f64) -> RichInlineStats {
    let mut line_count = 0;
    let mut max_line_width = 0.0;
    let mut cursor = RichInlineCursor::default();

    while let Some(line_width) = step_rich_inline_line::<
        fn(&PreparedRichInlineItem, f64, f64, LayoutCursor, LayoutCursor),
    >(prepared, max_width, &mut cursor, None)
    {
        line_count += 1;
        if line_width > max_line_width {
            max_line_width = line_width;
        }
    }

    RichInlineStats {
        line_count,
        max_line_width,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        RichInlineBreak, RichInlineItem, layout_next_rich_inline_line_range,
        materialize_rich_inline_line_range, measure_rich_inline_stats, prepare_rich_inline,
        walk_rich_inline_line_ranges,
    };

    #[test]
    fn rich_inline_layout_materializes_fragments() {
        let prepared = prepare_rich_inline(&[
            RichInlineItem {
                text: "Ship ".into(),
                font: "16px Test Sans".into(),
                break_behavior: RichInlineBreak::Normal,
                extra_width: 0.0,
            },
            RichInlineItem {
                text: "@maya".into(),
                font: "16px Test Sans".into(),
                break_behavior: RichInlineBreak::Never,
                extra_width: 12.0,
            },
        ]);
        let line = layout_next_rich_inline_line_range(&prepared, 320.0, None).expect("line");
        let materialized = materialize_rich_inline_line_range(&prepared, &line);
        assert!(!materialized.fragments.is_empty());
    }

    #[test]
    fn rich_inline_stats_count_lines() {
        let prepared = prepare_rich_inline(&[
            RichInlineItem {
                text: "Alpha ".into(),
                font: "16px Test Sans".into(),
                break_behavior: RichInlineBreak::Normal,
                extra_width: 0.0,
            },
            RichInlineItem {
                text: "beta gamma".into(),
                font: "16px Test Sans".into(),
                break_behavior: RichInlineBreak::Normal,
                extra_width: 0.0,
            },
        ]);
        let stats = measure_rich_inline_stats(&prepared, 60.0);
        assert!(stats.line_count > 0);
        assert!(stats.max_line_width > 0.0);
    }

    #[test]
    fn non_materializing_range_walker_matches_materialization() {
        let prepared = prepare_rich_inline(&[
            RichInlineItem {
                text: "Ship ".into(),
                font: "16px Test Sans".into(),
                break_behavior: RichInlineBreak::Normal,
                extra_width: 0.0,
            },
            RichInlineItem {
                text: "@maya".into(),
                font: "700 12px Test Sans".into(),
                break_behavior: RichInlineBreak::Never,
                extra_width: 18.0,
            },
            RichInlineItem {
                text: "'s rich note wraps cleanly".into(),
                font: "16px Test Sans".into(),
                break_behavior: RichInlineBreak::Normal,
                extra_width: 0.0,
            },
        ]);

        let mut ranged_lines = Vec::new();
        let range_line_count = walk_rich_inline_line_ranges(&prepared, 120.0, |line| {
            ranged_lines.push(line);
        });

        let mut materialized_lines = Vec::new();
        let materialized_line_count = walk_rich_inline_line_ranges(&prepared, 120.0, |range| {
            materialized_lines.push(materialize_rich_inline_line_range(&prepared, &range));
        });

        assert_eq!(range_line_count, materialized_line_count);
        assert_eq!(ranged_lines.len(), materialized_lines.len());

        let walked_max_line_width = ranged_lines
            .iter()
            .map(|line| line.width)
            .fold(0.0_f64, f64::max);
        assert_eq!(
            measure_rich_inline_stats(&prepared, 120.0),
            super::RichInlineStats {
                line_count: range_line_count,
                max_line_width: walked_max_line_width,
            }
        );

        for (range_line, materialized_line) in ranged_lines.iter().zip(materialized_lines.iter()) {
            assert_eq!(range_line.width, materialized_line.width);
            assert_eq!(range_line.end, materialized_line.end);
            assert_eq!(
                range_line.fragments.len(),
                materialized_line.fragments.len()
            );

            for (range_fragment, materialized_fragment) in range_line
                .fragments
                .iter()
                .zip(materialized_line.fragments.iter())
            {
                assert_eq!(range_fragment.item_index, materialized_fragment.item_index);
                assert_eq!(range_fragment.gap_before, materialized_fragment.gap_before);
                assert_eq!(
                    range_fragment.occupied_width,
                    materialized_fragment.occupied_width
                );
                assert_eq!(range_fragment.start, materialized_fragment.start);
                assert_eq!(range_fragment.end, materialized_fragment.end);
            }
        }
    }
}
