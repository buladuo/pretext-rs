use std::io::{self, Read};

use pretext_rs::{
    LayoutCursor, LayoutLine, LayoutLineRange, PrepareOptions, RichInlineBreak, RichInlineItem,
    SegmentBreakKind, WhiteSpaceMode, WordBreakMode, layout, layout_next_line, layout_with_lines,
    materialize_rich_inline_line_range, measure_line_stats, measure_rich_inline_stats,
    prepare_rich_inline, prepare_with_segments, walk_line_ranges, walk_rich_inline_line_ranges,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
struct BatchInput {
    cases: Vec<CaseInput>,
    #[serde(rename = "richCases", default)]
    rich_cases: Vec<RichCaseInput>,
}

#[derive(Debug, Deserialize)]
struct CaseInput {
    label: String,
    text: String,
    font: String,
    #[serde(rename = "whiteSpace")]
    white_space: Option<String>,
    #[serde(rename = "wordBreak")]
    word_break: Option<String>,
    widths: Vec<f64>,
    #[serde(rename = "variableWidths")]
    variable_widths: Option<Vec<f64>>,
}

#[derive(Debug, Deserialize)]
struct RichCaseInput {
    label: String,
    items: Vec<RichItemInput>,
    widths: Vec<f64>,
}

#[derive(Debug, Deserialize)]
struct RichItemInput {
    text: String,
    font: String,
    #[serde(rename = "breakBehavior")]
    break_behavior: Option<String>,
    #[serde(rename = "extraWidth")]
    extra_width: Option<f64>,
}

#[derive(Debug, Serialize)]
struct BatchOutput {
    results: Vec<CaseOutput>,
    #[serde(rename = "richResults")]
    rich_results: Vec<RichCaseOutput>,
}

#[derive(Debug, Serialize)]
struct CaseOutput {
    label: String,
    segments: Vec<String>,
    kinds: Vec<String>,
    #[serde(rename = "segmentWidths")]
    segment_widths: Vec<f64>,
    #[serde(rename = "breakableCounts")]
    breakable_counts: Vec<Option<usize>>,
    #[serde(rename = "discretionaryHyphenWidth")]
    discretionary_hyphen_width: f64,
    #[serde(rename = "segLevels")]
    seg_levels: Option<Vec<i8>>,
    widths: Vec<WidthOutput>,
    #[serde(rename = "variableStream")]
    variable_stream: Option<Vec<LineOutput>>,
}

#[derive(Debug, Serialize)]
struct WidthOutput {
    width: f64,
    #[serde(rename = "lineCount")]
    line_count: usize,
    height: f64,
    lines: Vec<LineOutput>,
    #[serde(rename = "streamedLines")]
    streamed_lines: Vec<LineOutput>,
    ranges: Vec<RangeOutput>,
    stats: StatsOutput,
}

#[derive(Debug, Serialize)]
struct LineOutput {
    text: String,
    width: f64,
    start: CursorOutput,
    end: CursorOutput,
}

#[derive(Debug, Serialize)]
struct RangeOutput {
    width: f64,
    start: CursorOutput,
    end: CursorOutput,
}

#[derive(Debug, Serialize)]
struct StatsOutput {
    #[serde(rename = "lineCount")]
    line_count: usize,
    #[serde(rename = "maxLineWidth")]
    max_line_width: f64,
}

#[derive(Debug, Serialize)]
struct RichCaseOutput {
    label: String,
    widths: Vec<RichWidthOutput>,
}

#[derive(Debug, Serialize)]
struct RichWidthOutput {
    width: f64,
    ranges: Vec<RichRangeLineOutput>,
    lines: Vec<RichMaterializedLineOutput>,
    stats: StatsOutput,
}

#[derive(Debug, Serialize)]
struct RichRangeLineOutput {
    width: f64,
    end: RichCursorOutput,
    fragments: Vec<RichFragmentRangeOutput>,
}

#[derive(Debug, Serialize)]
struct RichMaterializedLineOutput {
    width: f64,
    end: RichCursorOutput,
    fragments: Vec<RichFragmentOutput>,
}

#[derive(Debug, Serialize)]
struct RichFragmentRangeOutput {
    #[serde(rename = "itemIndex")]
    item_index: usize,
    #[serde(rename = "gapBefore")]
    gap_before: f64,
    #[serde(rename = "occupiedWidth")]
    occupied_width: f64,
    start: CursorOutput,
    end: CursorOutput,
}

#[derive(Debug, Serialize)]
struct RichFragmentOutput {
    #[serde(rename = "itemIndex")]
    item_index: usize,
    text: String,
    #[serde(rename = "gapBefore")]
    gap_before: f64,
    #[serde(rename = "occupiedWidth")]
    occupied_width: f64,
    start: CursorOutput,
    end: CursorOutput,
}

#[derive(Debug, Serialize)]
struct RichCursorOutput {
    #[serde(rename = "itemIndex")]
    item_index: usize,
    #[serde(rename = "segmentIndex")]
    segment_index: usize,
    #[serde(rename = "graphemeIndex")]
    grapheme_index: usize,
}

#[derive(Debug, Serialize)]
struct CursorOutput {
    #[serde(rename = "segmentIndex")]
    segment_index: usize,
    #[serde(rename = "graphemeIndex")]
    grapheme_index: usize,
}

fn parse_white_space(value: Option<&str>) -> Option<WhiteSpaceMode> {
    match value {
        None => None,
        Some("normal") => Some(WhiteSpaceMode::Normal),
        Some("pre-wrap") => Some(WhiteSpaceMode::PreWrap),
        Some(other) => panic!("unsupported white-space mode: {other}"),
    }
}

fn parse_word_break(value: Option<&str>) -> Option<WordBreakMode> {
    match value {
        None => None,
        Some("normal") => Some(WordBreakMode::Normal),
        Some("keep-all") => Some(WordBreakMode::KeepAll),
        Some(other) => panic!("unsupported word-break mode: {other}"),
    }
}

fn parse_rich_break(value: Option<&str>) -> RichInlineBreak {
    match value {
        None | Some("normal") => RichInlineBreak::Normal,
        Some("never") => RichInlineBreak::Never,
        Some(other) => panic!("unsupported rich-inline break behavior: {other}"),
    }
}

fn kind_name(kind: SegmentBreakKind) -> &'static str {
    match kind {
        SegmentBreakKind::Text => "text",
        SegmentBreakKind::Space => "space",
        SegmentBreakKind::PreservedSpace => "preserved-space",
        SegmentBreakKind::Tab => "tab",
        SegmentBreakKind::Glue => "glue",
        SegmentBreakKind::ZeroWidthBreak => "zero-width-break",
        SegmentBreakKind::SoftHyphen => "soft-hyphen",
        SegmentBreakKind::HardBreak => "hard-break",
    }
}

fn cursor_output(cursor: LayoutCursor) -> CursorOutput {
    CursorOutput {
        segment_index: cursor.segment_index,
        grapheme_index: cursor.grapheme_index,
    }
}

fn line_output(line: LayoutLine) -> LineOutput {
    LineOutput {
        text: line.text,
        width: line.width,
        start: cursor_output(line.start),
        end: cursor_output(line.end),
    }
}

fn range_output(line: LayoutLineRange) -> RangeOutput {
    RangeOutput {
        width: line.width,
        start: cursor_output(line.start),
        end: cursor_output(line.end),
    }
}

fn rich_cursor_output(cursor: pretext_rs::RichInlineCursor) -> RichCursorOutput {
    RichCursorOutput {
        item_index: cursor.item_index,
        segment_index: cursor.segment_index,
        grapheme_index: cursor.grapheme_index,
    }
}

fn collect_streamed_lines(
    prepared: &pretext_rs::PreparedTextWithSegments,
    width: f64,
    start: LayoutCursor,
) -> Vec<LineOutput> {
    let mut lines = Vec::new();
    let mut cursor = start;

    while let Some(line) = layout_next_line(prepared, &cursor, width) {
        cursor = line.end;
        lines.push(line_output(line));
    }

    lines
}

fn collect_streamed_lines_with_widths(
    prepared: &pretext_rs::PreparedTextWithSegments,
    widths: &[f64],
    start: LayoutCursor,
) -> Vec<LineOutput> {
    let mut lines = Vec::new();
    let mut cursor = start;

    for width in widths {
        let Some(line) = layout_next_line(prepared, &cursor, *width) else {
            break;
        };
        cursor = line.end;
        lines.push(line_output(line));
    }

    lines
}

fn main() {
    let mut input = String::new();
    io::stdin()
        .read_to_string(&mut input)
        .expect("failed to read stdin");
    let batch: BatchInput = serde_json::from_str(&input).expect("invalid compare batch JSON");

    let results = batch
        .cases
        .into_iter()
        .map(|case| {
            let options = PrepareOptions {
                white_space: parse_white_space(case.white_space.as_deref()),
                word_break: parse_word_break(case.word_break.as_deref()),
            };
            let prepared = prepare_with_segments(&case.text, &case.font, Some(options));

            let widths = case
                .widths
                .iter()
                .map(|width| {
                    let result = layout_with_lines(&prepared, *width, 19.0);
                    let plain = layout(&prepared, *width, 19.0);
                    let stats = measure_line_stats(&prepared, *width);
                    assert_eq!(plain.line_count, result.line_count);

                    let streamed_lines =
                        collect_streamed_lines(&prepared, *width, LayoutCursor::default());
                    let mut ranges = Vec::new();
                    walk_line_ranges(&prepared, *width, |line| ranges.push(range_output(line)));

                    WidthOutput {
                        width: *width,
                        line_count: result.line_count,
                        height: result.height,
                        lines: result.lines.into_iter().map(line_output).collect(),
                        streamed_lines,
                        ranges,
                        stats: StatsOutput {
                            line_count: stats.line_count,
                            max_line_width: stats.max_line_width,
                        },
                    }
                })
                .collect::<Vec<_>>();

            let variable_stream = case.variable_widths.as_ref().map(|widths| {
                collect_streamed_lines_with_widths(&prepared, widths, LayoutCursor::default())
            });

            CaseOutput {
                label: case.label,
                segments: prepared.segments().to_vec(),
                kinds: prepared
                    .kinds()
                    .iter()
                    .copied()
                    .map(kind_name)
                    .map(str::to_string)
                    .collect(),
                segment_widths: prepared.widths().to_vec(),
                breakable_counts: prepared
                    .breakable_fit_advances()
                    .iter()
                    .map(|advances| advances.as_ref().map(std::vec::Vec::len))
                    .collect(),
                discretionary_hyphen_width: prepared.discretionary_hyphen_width(),
                seg_levels: prepared.seg_levels().map(|levels| levels.to_vec()),
                widths,
                variable_stream,
            }
        })
        .collect();

    let rich_results = batch
        .rich_cases
        .into_iter()
        .map(|case| {
            let items = case
                .items
                .into_iter()
                .map(|item| RichInlineItem {
                    text: item.text,
                    font: item.font,
                    break_behavior: parse_rich_break(item.break_behavior.as_deref()),
                    extra_width: item.extra_width.unwrap_or(0.0),
                })
                .collect::<Vec<_>>();

            let prepared = prepare_rich_inline(&items);
            let widths = case
                .widths
                .into_iter()
                .map(|width| {
                    let mut ranges = Vec::new();
                    walk_rich_inline_line_ranges(&prepared, width, |line| {
                        ranges.push(RichRangeLineOutput {
                            width: line.width,
                            end: rich_cursor_output(line.end),
                            fragments: line
                                .fragments
                                .into_iter()
                                .map(|fragment| RichFragmentRangeOutput {
                                    item_index: fragment.item_index,
                                    gap_before: fragment.gap_before,
                                    occupied_width: fragment.occupied_width,
                                    start: cursor_output(fragment.start),
                                    end: cursor_output(fragment.end),
                                })
                                .collect(),
                        });
                    });

                    let lines = ranges
                        .iter()
                        .map(|range| {
                            let line = materialize_rich_inline_line_range(
                                &prepared,
                                &pretext_rs::RichInlineLineRange {
                                    fragments: range
                                        .fragments
                                        .iter()
                                        .map(|fragment| pretext_rs::RichInlineFragmentRange {
                                            item_index: fragment.item_index,
                                            gap_before: fragment.gap_before,
                                            occupied_width: fragment.occupied_width,
                                            start: LayoutCursor {
                                                segment_index: fragment.start.segment_index,
                                                grapheme_index: fragment.start.grapheme_index,
                                            },
                                            end: LayoutCursor {
                                                segment_index: fragment.end.segment_index,
                                                grapheme_index: fragment.end.grapheme_index,
                                            },
                                        })
                                        .collect(),
                                    width: range.width,
                                    end: pretext_rs::RichInlineCursor {
                                        item_index: range.end.item_index,
                                        segment_index: range.end.segment_index,
                                        grapheme_index: range.end.grapheme_index,
                                    },
                                },
                            );
                            RichMaterializedLineOutput {
                                width: line.width,
                                end: rich_cursor_output(line.end),
                                fragments: line
                                    .fragments
                                    .into_iter()
                                    .map(|fragment| RichFragmentOutput {
                                        item_index: fragment.item_index,
                                        text: fragment.text,
                                        gap_before: fragment.gap_before,
                                        occupied_width: fragment.occupied_width,
                                        start: cursor_output(fragment.start),
                                        end: cursor_output(fragment.end),
                                    })
                                    .collect(),
                            }
                        })
                        .collect::<Vec<_>>();

                    let stats = measure_rich_inline_stats(&prepared, width);

                    RichWidthOutput {
                        width,
                        ranges,
                        lines,
                        stats: StatsOutput {
                            line_count: stats.line_count,
                            max_line_width: stats.max_line_width,
                        },
                    }
                })
                .collect();

            RichCaseOutput {
                label: case.label,
                widths,
            }
        })
        .collect();

    let output = BatchOutput {
        results,
        rich_results,
    };
    println!(
        "{}",
        serde_json::to_string_pretty(&output).expect("failed to serialize compare batch output")
    );
}
