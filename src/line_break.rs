use crate::{
    analysis::SegmentBreakKind,
    layout::{LayoutCursor, LineStats, PreparedText},
    measurement::get_engine_profile,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PreparedLineChunk {
    pub start_segment_index: usize,
    pub end_segment_index: usize,
    pub consumed_end_segment_index: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InternalLayoutLine {
    pub start_segment_index: usize,
    pub start_grapheme_index: usize,
    pub end_segment_index: usize,
    pub end_grapheme_index: usize,
    pub width: f64,
}

fn is_skippable_line_start(kind: SegmentBreakKind) -> bool {
    matches!(
        kind,
        SegmentBreakKind::Space | SegmentBreakKind::ZeroWidthBreak | SegmentBreakKind::SoftHyphen
    )
}

fn normalize_line_start_segment_index(
    prepared: &PreparedText,
    mut segment_index: usize,
    end_segment_index: usize,
) -> usize {
    while segment_index < end_segment_index {
        if !is_skippable_line_start(prepared.kinds[segment_index]) {
            break;
        }
        segment_index += 1;
    }
    segment_index
}

fn is_break_after(kind: SegmentBreakKind) -> bool {
    matches!(
        kind,
        SegmentBreakKind::Space
            | SegmentBreakKind::PreservedSpace
            | SegmentBreakKind::Tab
            | SegmentBreakKind::ZeroWidthBreak
            | SegmentBreakKind::SoftHyphen
    )
}

fn get_tab_advance(line_width: f64, tab_stop_advance: f64) -> f64 {
    if tab_stop_advance <= 0.0 {
        return 0.0;
    }
    let remainder = line_width % tab_stop_advance;
    if remainder.abs() <= 1e-6 {
        tab_stop_advance
    } else {
        tab_stop_advance - remainder
    }
}

fn find_chunk_index(prepared: &PreparedText, segment_index: usize) -> Option<usize> {
    let mut lo = 0usize;
    let mut hi = prepared.chunks.len();
    while lo < hi {
        let mid = (lo + hi) / 2;
        if segment_index < prepared.chunks[mid].consumed_end_segment_index {
            hi = mid;
        } else {
            lo = mid + 1;
        }
    }
    (lo < prepared.chunks.len()).then_some(lo)
}

fn normalize_cursor_to_chunk_start(
    prepared: &PreparedText,
    cursor: &mut LayoutCursor,
) -> Option<usize> {
    if prepared.widths.is_empty() {
        return None;
    }

    let mut chunk_index = find_chunk_index(prepared, cursor.segment_index)?;
    loop {
        let chunk = prepared.chunks[chunk_index];

        if chunk.start_segment_index != chunk.end_segment_index
            && cursor.grapheme_index == 0
            && cursor.segment_index >= chunk.end_segment_index
        {
            cursor.segment_index = chunk.consumed_end_segment_index;
            chunk_index = find_chunk_index(prepared, cursor.segment_index)?;
            continue;
        }

        if cursor.segment_index < chunk.start_segment_index {
            cursor.segment_index = chunk.start_segment_index;
            cursor.grapheme_index = 0;
        }

        if cursor.grapheme_index > 0 || chunk.start_segment_index == chunk.end_segment_index {
            return Some(chunk_index);
        }

        let segment_index = normalize_line_start_segment_index(
            prepared,
            cursor.segment_index,
            chunk.end_segment_index,
        );
        if segment_index < chunk.end_segment_index {
            cursor.segment_index = segment_index;
            cursor.grapheme_index = 0;
            return Some(chunk_index);
        }

        if chunk.consumed_end_segment_index >= prepared.widths.len() {
            return None;
        }

        cursor.segment_index = chunk.consumed_end_segment_index;
        cursor.grapheme_index = 0;
        chunk_index = find_chunk_index(prepared, cursor.segment_index)?;
    }
}

pub fn normalize_line_start(prepared: &PreparedText, start: &LayoutCursor) -> Option<LayoutCursor> {
    if prepared.widths.is_empty() && prepared.chunks.is_empty() {
        return None;
    }
    let mut cursor = *start;
    normalize_cursor_to_chunk_start(prepared, &mut cursor)?;
    if cursor.segment_index >= prepared.widths.len() {
        let chunk_index = find_chunk_index(prepared, start.segment_index)?;
        let chunk = prepared.chunks[chunk_index];
        if chunk.start_segment_index == chunk.end_segment_index {
            return Some(LayoutCursor {
                segment_index: chunk.start_segment_index,
                grapheme_index: 0,
            });
        }
    }
    Some(cursor)
}

fn fit_soft_hyphen_break(
    grapheme_fit_advances: &[f64],
    initial_width: f64,
    max_width: f64,
    line_fit_epsilon: f64,
    discretionary_hyphen_width: f64,
) -> (usize, f64) {
    let mut fit_count = 0usize;
    let mut fitted_width = initial_width;

    while fit_count < grapheme_fit_advances.len() {
        let next_width = fitted_width + grapheme_fit_advances[fit_count];
        let next_line_width = if fit_count + 1 < grapheme_fit_advances.len() {
            next_width + discretionary_hyphen_width
        } else {
            next_width
        };
        if next_line_width > max_width + line_fit_epsilon {
            break;
        }
        fitted_width = next_width;
        fit_count += 1;
    }

    (fit_count, fitted_width)
}

fn step_prepared_simple_line_geometry(
    prepared: &PreparedText,
    cursor: &mut LayoutCursor,
    max_width: f64,
) -> Option<f64> {
    let fit_limit = max_width + get_engine_profile().line_fit_epsilon;
    let mut line_width = 0.0;
    let mut has_content = false;
    let mut line_end_segment_index = cursor.segment_index;
    let mut line_end_grapheme_index = cursor.grapheme_index;
    let mut pending_break_segment_index: Option<usize> = None;
    let mut pending_break_paint_width = 0.0;

    for i in cursor.segment_index..prepared.widths.len() {
        let width = prepared.widths[i];
        let kind = prepared.kinds[i];
        let break_after = is_break_after(kind);
        let start_grapheme_index = if i == cursor.segment_index {
            cursor.grapheme_index
        } else {
            0
        };
        let breakable_fit_advance = prepared.breakable_fit_advances[i].as_ref();

        if !has_content {
            if start_grapheme_index > 0 || (width > max_width && breakable_fit_advance.is_some()) {
                let fit_advances = breakable_fit_advance.expect("breakable fit advances");
                let first_grapheme_width = fit_advances[start_grapheme_index];

                has_content = true;
                line_width = first_grapheme_width;
                line_end_segment_index = i;
                line_end_grapheme_index = start_grapheme_index + 1;

                for (g, gw) in fit_advances
                    .iter()
                    .enumerate()
                    .skip(start_grapheme_index + 1)
                {
                    if line_width + gw > fit_limit {
                        cursor.segment_index = line_end_segment_index;
                        cursor.grapheme_index = line_end_grapheme_index;
                        return Some(line_width);
                    }
                    line_width += gw;
                    line_end_segment_index = i;
                    line_end_grapheme_index = g + 1;
                }

                if line_end_segment_index == i && line_end_grapheme_index == fit_advances.len() {
                    line_end_segment_index = i + 1;
                    line_end_grapheme_index = 0;
                }
            } else {
                has_content = true;
                line_width = width;
                line_end_segment_index = i + 1;
                line_end_grapheme_index = 0;
            }

            if break_after {
                pending_break_segment_index = Some(i + 1);
                pending_break_paint_width = line_width - width;
            }
            continue;
        }

        if line_width + width > fit_limit {
            if break_after {
                cursor.segment_index = i + 1;
                cursor.grapheme_index = 0;
                return Some(line_width);
            }

            if let Some(pending_index) = pending_break_segment_index {
                if line_end_segment_index > pending_index
                    || (line_end_segment_index == pending_index && line_end_grapheme_index > 0)
                {
                    cursor.segment_index = line_end_segment_index;
                    cursor.grapheme_index = line_end_grapheme_index;
                    return Some(line_width);
                }
                cursor.segment_index = pending_index;
                cursor.grapheme_index = 0;
                return Some(pending_break_paint_width);
            }

            cursor.segment_index = line_end_segment_index;
            cursor.grapheme_index = line_end_grapheme_index;
            return Some(line_width);
        }

        line_width += width;
        line_end_segment_index = i + 1;
        line_end_grapheme_index = 0;
        if break_after {
            pending_break_segment_index = Some(i + 1);
            pending_break_paint_width = line_width - width;
        }
    }

    if !has_content {
        return None;
    }
    cursor.segment_index = line_end_segment_index;
    cursor.grapheme_index = line_end_grapheme_index;
    Some(line_width)
}

fn step_prepared_chunk_line_geometry(
    prepared: &PreparedText,
    cursor: &mut LayoutCursor,
    chunk_index: usize,
    max_width: f64,
) -> Option<f64> {
    let chunk = prepared.chunks[chunk_index];
    if chunk.start_segment_index == chunk.end_segment_index {
        cursor.segment_index = chunk.consumed_end_segment_index;
        cursor.grapheme_index = 0;
        return Some(0.0);
    }

    let engine_profile = get_engine_profile();
    let line_fit_epsilon = engine_profile.line_fit_epsilon;
    let fit_limit = max_width + line_fit_epsilon;

    let mut line_width = 0.0;
    let mut has_content = false;
    let mut line_end_segment_index = cursor.segment_index;
    let mut line_end_grapheme_index = cursor.grapheme_index;
    let mut pending_break_segment_index: Option<usize> = None;
    let mut pending_break_fit_width = 0.0;
    let mut pending_break_paint_width = 0.0;
    let mut pending_break_kind: Option<SegmentBreakKind> = None;

    for i in cursor.segment_index..chunk.end_segment_index {
        let kind = prepared.kinds[i];
        let break_after = is_break_after(kind);
        let start_grapheme_index = if i == cursor.segment_index {
            cursor.grapheme_index
        } else {
            0
        };
        let width = if kind == SegmentBreakKind::Tab {
            get_tab_advance(line_width, prepared.tab_stop_advance)
        } else {
            prepared.widths[i]
        };

        if kind == SegmentBreakKind::SoftHyphen && start_grapheme_index == 0 {
            if has_content {
                line_end_segment_index = i + 1;
                line_end_grapheme_index = 0;
                pending_break_segment_index = Some(i + 1);
                pending_break_fit_width = line_width + prepared.discretionary_hyphen_width;
                pending_break_paint_width = line_width + prepared.discretionary_hyphen_width;
                pending_break_kind = Some(kind);
            }
            continue;
        }

        if !has_content {
            if start_grapheme_index > 0 {
                let fit_advances = prepared.breakable_fit_advances[i]
                    .as_ref()
                    .expect("breakable fit advances");
                for (g, gw) in fit_advances.iter().enumerate().skip(start_grapheme_index) {
                    if !has_content {
                        has_content = true;
                        line_end_segment_index = i;
                        line_end_grapheme_index = g + 1;
                        line_width = *gw;
                    } else {
                        if line_width + gw > fit_limit {
                            cursor.segment_index = line_end_segment_index;
                            cursor.grapheme_index = line_end_grapheme_index;
                            return Some(line_width);
                        }
                        line_width += gw;
                        line_end_segment_index = i;
                        line_end_grapheme_index = g + 1;
                    }
                }
                if has_content
                    && line_end_segment_index == i
                    && line_end_grapheme_index == fit_advances.len()
                {
                    line_end_segment_index = i + 1;
                    line_end_grapheme_index = 0;
                }
            } else if width > max_width && prepared.breakable_fit_advances[i].is_some() {
                let fit_advances = prepared.breakable_fit_advances[i]
                    .as_ref()
                    .expect("breakable fit advances");
                for (g, gw) in fit_advances.iter().enumerate() {
                    if !has_content {
                        has_content = true;
                        line_end_segment_index = i;
                        line_end_grapheme_index = g + 1;
                        line_width = *gw;
                    } else {
                        if line_width + gw > fit_limit {
                            cursor.segment_index = line_end_segment_index;
                            cursor.grapheme_index = line_end_grapheme_index;
                            return Some(line_width);
                        }
                        line_width += gw;
                        line_end_segment_index = i;
                        line_end_grapheme_index = g + 1;
                    }
                }
                if has_content
                    && line_end_segment_index == i
                    && line_end_grapheme_index == fit_advances.len()
                {
                    line_end_segment_index = i + 1;
                    line_end_grapheme_index = 0;
                }
            } else {
                has_content = true;
                line_end_segment_index = i + 1;
                line_end_grapheme_index = 0;
                line_width = width;
            }

            if break_after {
                let fit_advance = if kind == SegmentBreakKind::Tab {
                    0.0
                } else {
                    prepared.line_end_fit_advances[i]
                };
                let paint_advance = if kind == SegmentBreakKind::Tab {
                    width
                } else {
                    prepared.line_end_paint_advances[i]
                };
                pending_break_segment_index = Some(i + 1);
                pending_break_fit_width = line_width - width + fit_advance;
                pending_break_paint_width = line_width - width + paint_advance;
                pending_break_kind = Some(kind);
            }
            continue;
        }

        let new_width = line_width + width;
        if new_width > fit_limit {
            let current_break_fit_width = line_width
                + if kind == SegmentBreakKind::Tab {
                    0.0
                } else {
                    prepared.line_end_fit_advances[i]
                };
            let current_break_paint_width = line_width
                + if kind == SegmentBreakKind::Tab {
                    width
                } else {
                    prepared.line_end_paint_advances[i]
                };

            if pending_break_kind == Some(SegmentBreakKind::SoftHyphen)
                && engine_profile.prefer_early_soft_hyphen_break
                && pending_break_fit_width <= fit_limit
            {
                cursor.segment_index = pending_break_segment_index.expect("pending break");
                cursor.grapheme_index = 0;
                return Some(pending_break_paint_width);
            }

            if pending_break_kind == Some(SegmentBreakKind::SoftHyphen) {
                if let Some(fit_widths) = prepared.breakable_fit_advances[i].as_ref() {
                    let (fit_count, fitted_width) = fit_soft_hyphen_break(
                        fit_widths,
                        line_width,
                        max_width,
                        line_fit_epsilon,
                        prepared.discretionary_hyphen_width,
                    );

                    if fit_count == fit_widths.len() {
                        line_width = fitted_width;
                        line_end_segment_index = i + 1;
                        line_end_grapheme_index = 0;
                        pending_break_segment_index = None;
                        pending_break_fit_width = 0.0;
                        pending_break_paint_width = 0.0;
                    } else if fit_count > 0 {
                        cursor.segment_index = i;
                        cursor.grapheme_index = fit_count;
                        return Some(fitted_width + prepared.discretionary_hyphen_width);
                    } else if pending_break_fit_width <= fit_limit {
                        cursor.segment_index = pending_break_segment_index.expect("pending break");
                        cursor.grapheme_index = 0;
                        return Some(pending_break_paint_width);
                    }
                } else if pending_break_fit_width <= fit_limit {
                    cursor.segment_index = pending_break_segment_index.expect("pending break");
                    cursor.grapheme_index = 0;
                    return Some(pending_break_paint_width);
                }
            }

            if break_after && current_break_fit_width <= fit_limit {
                cursor.segment_index = i + 1;
                cursor.grapheme_index = 0;
                return Some(current_break_paint_width);
            }

            if let Some(pending_index) = pending_break_segment_index {
                if pending_break_fit_width <= fit_limit {
                    if line_end_segment_index > pending_index
                        || (line_end_segment_index == pending_index && line_end_grapheme_index > 0)
                    {
                        cursor.segment_index = line_end_segment_index;
                        cursor.grapheme_index = line_end_grapheme_index;
                        return Some(line_width);
                    }
                    cursor.segment_index = pending_index;
                    cursor.grapheme_index = 0;
                    return Some(pending_break_paint_width);
                }
            }

            if width > max_width && prepared.breakable_fit_advances[i].is_some() {
                cursor.segment_index = line_end_segment_index;
                cursor.grapheme_index = line_end_grapheme_index;
                return Some(line_width);
            }

            cursor.segment_index = line_end_segment_index;
            cursor.grapheme_index = line_end_grapheme_index;
            return Some(line_width);
        }

        line_width += width;
        line_end_segment_index = i + 1;
        line_end_grapheme_index = 0;

        if break_after {
            let fit_advance = if kind == SegmentBreakKind::Tab {
                0.0
            } else {
                prepared.line_end_fit_advances[i]
            };
            let paint_advance = if kind == SegmentBreakKind::Tab {
                width
            } else {
                prepared.line_end_paint_advances[i]
            };
            pending_break_segment_index = Some(i + 1);
            pending_break_fit_width = line_width - width + fit_advance;
            pending_break_paint_width = line_width - width + paint_advance;
            pending_break_kind = Some(kind);
        }
    }

    if pending_break_segment_index == Some(chunk.consumed_end_segment_index)
        && line_end_grapheme_index == 0
    {
        cursor.segment_index = chunk.consumed_end_segment_index;
        cursor.grapheme_index = 0;
        return Some(pending_break_paint_width);
    }

    if !has_content {
        return None;
    }

    cursor.segment_index = chunk.consumed_end_segment_index;
    cursor.grapheme_index = 0;
    Some(line_width)
}

fn step_line_internal(
    prepared: &PreparedText,
    cursor: &mut LayoutCursor,
    max_width: f64,
) -> Option<(LayoutCursor, f64)> {
    let chunk_index = normalize_cursor_to_chunk_start(prepared, cursor)?;
    let line_start = *cursor;
    let width = if prepared.simple_line_walk_fast_path {
        step_prepared_simple_line_geometry(prepared, cursor, max_width)?
    } else {
        step_prepared_chunk_line_geometry(prepared, cursor, chunk_index, max_width)?
    };
    Some((line_start, width))
}

pub fn count_prepared_lines(prepared: &PreparedText, max_width: f64) -> usize {
    walk_prepared_lines_raw(prepared, max_width, |_, _, _, _, _| {})
}

fn walk_prepared_lines_simple<F>(prepared: &PreparedText, max_width: f64, on_line: &mut F) -> usize
where
    F: FnMut(f64, usize, usize, usize, usize),
{
    let fit_limit = max_width + get_engine_profile().line_fit_epsilon;
    let mut line_count = 0usize;
    let mut line_width = 0.0;
    let mut has_content = false;
    let mut line_start_segment_index = 0usize;
    let mut line_start_grapheme_index = 0usize;
    let mut line_end_segment_index = 0usize;
    let mut line_end_grapheme_index = 0usize;
    let mut pending_break_segment_index: Option<usize> = None;
    let mut pending_break_paint_width = 0.0;

    let mut i = 0usize;
    while i < prepared.widths.len() {
        if !has_content {
            i = normalize_line_start_segment_index(prepared, i, prepared.widths.len());
            if i >= prepared.widths.len() {
                break;
            }
        }

        let width = prepared.widths[i];
        let kind = prepared.kinds[i];
        let break_after = is_break_after(kind);

        if !has_content {
            if width > max_width && prepared.breakable_fit_advances[i].is_some() {
                let fit_advances = prepared.breakable_fit_advances[i]
                    .as_ref()
                    .expect("breakable fit advances");
                for (g, gw) in fit_advances.iter().enumerate() {
                    if !has_content {
                        has_content = true;
                        line_start_segment_index = i;
                        line_start_grapheme_index = g;
                        line_end_segment_index = i;
                        line_end_grapheme_index = g + 1;
                        line_width = *gw;
                    } else if line_width + gw > fit_limit {
                        line_count += 1;
                        on_line(
                            line_width,
                            line_start_segment_index,
                            line_start_grapheme_index,
                            line_end_segment_index,
                            line_end_grapheme_index,
                        );
                        has_content = true;
                        line_start_segment_index = i;
                        line_start_grapheme_index = g;
                        line_end_segment_index = i;
                        line_end_grapheme_index = g + 1;
                        line_width = *gw;
                        pending_break_segment_index = None;
                        pending_break_paint_width = 0.0;
                    } else {
                        line_width += gw;
                        line_end_segment_index = i;
                        line_end_grapheme_index = g + 1;
                    }
                }
                if has_content
                    && line_end_segment_index == i
                    && line_end_grapheme_index == fit_advances.len()
                {
                    line_end_segment_index = i + 1;
                    line_end_grapheme_index = 0;
                }
            } else {
                has_content = true;
                line_start_segment_index = i;
                line_start_grapheme_index = 0;
                line_end_segment_index = i + 1;
                line_end_grapheme_index = 0;
                line_width = width;
            }

            if break_after {
                pending_break_segment_index = Some(i + 1);
                pending_break_paint_width = line_width - width;
            }
            i += 1;
            continue;
        }

        let new_width = line_width + width;
        if new_width > fit_limit {
            if break_after {
                line_width += width;
                line_end_segment_index = i + 1;
                line_end_grapheme_index = 0;
                line_count += 1;
                on_line(
                    line_width - width,
                    line_start_segment_index,
                    line_start_grapheme_index,
                    i + 1,
                    0,
                );
                line_width = 0.0;
                has_content = false;
                pending_break_segment_index = None;
                pending_break_paint_width = 0.0;
                i += 1;
                continue;
            }

            if let Some(pending_index) = pending_break_segment_index {
                if line_end_segment_index > pending_index
                    || (line_end_segment_index == pending_index && line_end_grapheme_index > 0)
                {
                    line_count += 1;
                    on_line(
                        line_width,
                        line_start_segment_index,
                        line_start_grapheme_index,
                        line_end_segment_index,
                        line_end_grapheme_index,
                    );
                } else {
                    line_count += 1;
                    on_line(
                        pending_break_paint_width,
                        line_start_segment_index,
                        line_start_grapheme_index,
                        pending_index,
                        0,
                    );
                }
                line_width = 0.0;
                has_content = false;
                pending_break_segment_index = None;
                pending_break_paint_width = 0.0;
                continue;
            }

            if width > max_width && prepared.breakable_fit_advances[i].is_some() {
                line_count += 1;
                on_line(
                    line_width,
                    line_start_segment_index,
                    line_start_grapheme_index,
                    line_end_segment_index,
                    line_end_grapheme_index,
                );
                line_width = 0.0;
                has_content = false;
                pending_break_segment_index = None;
                pending_break_paint_width = 0.0;
                continue;
            }

            line_count += 1;
            on_line(
                line_width,
                line_start_segment_index,
                line_start_grapheme_index,
                line_end_segment_index,
                line_end_grapheme_index,
            );
            line_width = 0.0;
            has_content = false;
            pending_break_segment_index = None;
            pending_break_paint_width = 0.0;
            continue;
        }

        line_width += width;
        line_end_segment_index = i + 1;
        line_end_grapheme_index = 0;
        if break_after {
            pending_break_segment_index = Some(i + 1);
            pending_break_paint_width = line_width - width;
        }
        i += 1;
    }

    if has_content {
        line_count += 1;
        on_line(
            line_width,
            line_start_segment_index,
            line_start_grapheme_index,
            line_end_segment_index,
            line_end_grapheme_index,
        );
    }

    line_count
}

fn walk_prepared_lines_chunk<F>(prepared: &PreparedText, max_width: f64, on_line: &mut F) -> usize
where
    F: FnMut(f64, usize, usize, usize, usize),
{
    let engine_profile = get_engine_profile();
    let fit_limit = max_width + engine_profile.line_fit_epsilon;
    let mut line_count = 0usize;

    for chunk in &prepared.chunks {
        if chunk.start_segment_index == chunk.end_segment_index {
            line_count += 1;
            on_line(
                0.0,
                chunk.start_segment_index,
                0,
                chunk.consumed_end_segment_index,
                0,
            );
            continue;
        }

        let mut line_width = 0.0;
        let mut has_content = false;
        let mut line_start_segment_index = chunk.start_segment_index;
        let mut line_start_grapheme_index = 0usize;
        let mut line_end_segment_index = chunk.start_segment_index;
        let mut line_end_grapheme_index = 0usize;
        let mut pending_break_segment_index: Option<usize> = None;
        let mut pending_break_fit_width = 0.0;
        let mut pending_break_paint_width = 0.0;
        let mut pending_break_kind: Option<SegmentBreakKind> = None;

        let mut i = chunk.start_segment_index;
        while i < chunk.end_segment_index {
            if !has_content {
                i = normalize_line_start_segment_index(prepared, i, chunk.end_segment_index);
                if i >= chunk.end_segment_index {
                    break;
                }
            }

            let kind = prepared.kinds[i];
            let break_after = is_break_after(kind);
            let width = if kind == SegmentBreakKind::Tab {
                get_tab_advance(line_width, prepared.tab_stop_advance)
            } else {
                prepared.widths[i]
            };

            if kind == SegmentBreakKind::SoftHyphen {
                if has_content {
                    line_end_segment_index = i + 1;
                    line_end_grapheme_index = 0;
                    pending_break_segment_index = Some(i + 1);
                    pending_break_fit_width = line_width + prepared.discretionary_hyphen_width;
                    pending_break_paint_width = line_width + prepared.discretionary_hyphen_width;
                    pending_break_kind = Some(kind);
                }
                i += 1;
                continue;
            }

            if !has_content {
                if width > max_width && prepared.breakable_fit_advances[i].is_some() {
                    let fit_advances = prepared.breakable_fit_advances[i]
                        .as_ref()
                        .expect("breakable fit advances");
                    for (g, gw) in fit_advances.iter().enumerate() {
                        if !has_content {
                            has_content = true;
                            line_start_segment_index = i;
                            line_start_grapheme_index = g;
                            line_end_segment_index = i;
                            line_end_grapheme_index = g + 1;
                            line_width = *gw;
                        } else if line_width + gw > fit_limit {
                            line_count += 1;
                            on_line(
                                line_width,
                                line_start_segment_index,
                                line_start_grapheme_index,
                                line_end_segment_index,
                                line_end_grapheme_index,
                            );
                            has_content = true;
                            line_start_segment_index = i;
                            line_start_grapheme_index = g;
                            line_end_segment_index = i;
                            line_end_grapheme_index = g + 1;
                            line_width = *gw;
                            pending_break_segment_index = None;
                            pending_break_fit_width = 0.0;
                            pending_break_paint_width = 0.0;
                            pending_break_kind = None;
                        } else {
                            line_width += gw;
                            line_end_segment_index = i;
                            line_end_grapheme_index = g + 1;
                        }
                    }
                    if has_content
                        && line_end_segment_index == i
                        && line_end_grapheme_index == fit_advances.len()
                    {
                        line_end_segment_index = i + 1;
                        line_end_grapheme_index = 0;
                    }
                } else {
                    has_content = true;
                    line_start_segment_index = i;
                    line_start_grapheme_index = 0;
                    line_end_segment_index = i + 1;
                    line_end_grapheme_index = 0;
                    line_width = width;
                }

                if break_after {
                    let fit_advance = if kind == SegmentBreakKind::Tab {
                        0.0
                    } else {
                        prepared.line_end_fit_advances[i]
                    };
                    let paint_advance = if kind == SegmentBreakKind::Tab {
                        width
                    } else {
                        prepared.line_end_paint_advances[i]
                    };
                    pending_break_segment_index = Some(i + 1);
                    pending_break_fit_width = line_width - width + fit_advance;
                    pending_break_paint_width = line_width - width + paint_advance;
                    pending_break_kind = Some(kind);
                }

                i += 1;
                continue;
            }

            let new_width = line_width + width;
            if new_width > fit_limit {
                let current_break_fit_width = line_width
                    + if kind == SegmentBreakKind::Tab {
                        0.0
                    } else {
                        prepared.line_end_fit_advances[i]
                    };
                let current_break_paint_width = line_width
                    + if kind == SegmentBreakKind::Tab {
                        width
                    } else {
                        prepared.line_end_paint_advances[i]
                    };

                if pending_break_kind == Some(SegmentBreakKind::SoftHyphen)
                    && engine_profile.prefer_early_soft_hyphen_break
                    && pending_break_fit_width <= fit_limit
                {
                    line_count += 1;
                    on_line(
                        pending_break_paint_width,
                        line_start_segment_index,
                        line_start_grapheme_index,
                        pending_break_segment_index.expect("pending break"),
                        0,
                    );
                    line_width = 0.0;
                    has_content = false;
                    pending_break_segment_index = None;
                    pending_break_fit_width = 0.0;
                    pending_break_paint_width = 0.0;
                    pending_break_kind = None;
                    continue;
                }

                if pending_break_kind == Some(SegmentBreakKind::SoftHyphen)
                    && prepared.breakable_fit_advances[i].is_some()
                {
                    let fit_widths = prepared.breakable_fit_advances[i]
                        .as_ref()
                        .expect("breakable fit advances");
                    let (fit_count, fitted_width) = fit_soft_hyphen_break(
                        fit_widths,
                        line_width,
                        max_width,
                        engine_profile.line_fit_epsilon,
                        prepared.discretionary_hyphen_width,
                    );
                    if fit_count > 0 {
                        pending_break_segment_index = None;
                        pending_break_fit_width = 0.0;
                        pending_break_paint_width = 0.0;

                        if fit_count == fit_widths.len() {
                            line_width = fitted_width;
                            line_end_segment_index = i + 1;
                            line_end_grapheme_index = 0;
                            i += 1;
                            continue;
                        }

                        line_count += 1;
                        on_line(
                            fitted_width + prepared.discretionary_hyphen_width,
                            line_start_segment_index,
                            line_start_grapheme_index,
                            i,
                            fit_count,
                        );

                        has_content = false;
                        line_start_segment_index = i;
                        line_start_grapheme_index = fit_count;

                        let mut remainder_width = 0.0;
                        let mut remainder_has_content = false;
                        for (g, gw) in fit_widths.iter().enumerate().skip(fit_count) {
                            if !remainder_has_content {
                                remainder_has_content = true;
                                has_content = true;
                                line_start_segment_index = i;
                                line_start_grapheme_index = g;
                                line_end_segment_index = i;
                                line_end_grapheme_index = g + 1;
                                remainder_width = *gw;
                            } else if remainder_width + gw > fit_limit {
                                line_count += 1;
                                on_line(
                                    remainder_width,
                                    line_start_segment_index,
                                    line_start_grapheme_index,
                                    line_end_segment_index,
                                    line_end_grapheme_index,
                                );
                                line_start_segment_index = i;
                                line_start_grapheme_index = g;
                                line_end_segment_index = i;
                                line_end_grapheme_index = g + 1;
                                remainder_width = *gw;
                            } else {
                                remainder_width += gw;
                                line_end_segment_index = i;
                                line_end_grapheme_index = g + 1;
                            }
                        }
                        line_width = remainder_width;
                        if line_end_segment_index == i
                            && line_end_grapheme_index == fit_widths.len()
                        {
                            line_end_segment_index = i + 1;
                            line_end_grapheme_index = 0;
                        }
                        i += 1;
                        continue;
                    }
                }

                if break_after && current_break_fit_width <= fit_limit {
                    line_count += 1;
                    on_line(
                        current_break_paint_width,
                        line_start_segment_index,
                        line_start_grapheme_index,
                        i + 1,
                        0,
                    );
                    line_width = 0.0;
                    has_content = false;
                    pending_break_segment_index = None;
                    pending_break_fit_width = 0.0;
                    pending_break_paint_width = 0.0;
                    pending_break_kind = None;
                    i += 1;
                    continue;
                }

                if let Some(pending_index) = pending_break_segment_index {
                    if pending_break_fit_width <= fit_limit {
                        if line_end_segment_index > pending_index
                            || (line_end_segment_index == pending_index
                                && line_end_grapheme_index > 0)
                        {
                            line_count += 1;
                            on_line(
                                line_width,
                                line_start_segment_index,
                                line_start_grapheme_index,
                                line_end_segment_index,
                                line_end_grapheme_index,
                            );
                        } else {
                            line_count += 1;
                            on_line(
                                pending_break_paint_width,
                                line_start_segment_index,
                                line_start_grapheme_index,
                                pending_index,
                                0,
                            );
                            i = pending_index;
                        }
                        line_width = 0.0;
                        has_content = false;
                        pending_break_segment_index = None;
                        pending_break_fit_width = 0.0;
                        pending_break_paint_width = 0.0;
                        pending_break_kind = None;
                        continue;
                    }
                }

                if width > max_width && prepared.breakable_fit_advances[i].is_some() {
                    line_count += 1;
                    on_line(
                        line_width,
                        line_start_segment_index,
                        line_start_grapheme_index,
                        line_end_segment_index,
                        line_end_grapheme_index,
                    );
                    line_width = 0.0;
                    has_content = false;
                    pending_break_segment_index = None;
                    pending_break_fit_width = 0.0;
                    pending_break_paint_width = 0.0;
                    pending_break_kind = None;
                    continue;
                }

                line_count += 1;
                on_line(
                    line_width,
                    line_start_segment_index,
                    line_start_grapheme_index,
                    line_end_segment_index,
                    line_end_grapheme_index,
                );
                line_width = 0.0;
                has_content = false;
                pending_break_segment_index = None;
                pending_break_fit_width = 0.0;
                pending_break_paint_width = 0.0;
                pending_break_kind = None;
                continue;
            }

            line_width += width;
            line_end_segment_index = i + 1;
            line_end_grapheme_index = 0;

            if break_after {
                let fit_advance = if kind == SegmentBreakKind::Tab {
                    0.0
                } else {
                    prepared.line_end_fit_advances[i]
                };
                let paint_advance = if kind == SegmentBreakKind::Tab {
                    width
                } else {
                    prepared.line_end_paint_advances[i]
                };
                pending_break_segment_index = Some(i + 1);
                pending_break_fit_width = line_width - width + fit_advance;
                pending_break_paint_width = line_width - width + paint_advance;
                pending_break_kind = Some(kind);
            }

            i += 1;
        }

        if has_content {
            let final_paint_width =
                if pending_break_segment_index == Some(chunk.consumed_end_segment_index) {
                    pending_break_paint_width
                } else {
                    line_width
                };
            line_count += 1;
            on_line(
                final_paint_width,
                line_start_segment_index,
                line_start_grapheme_index,
                chunk.consumed_end_segment_index,
                0,
            );
        }
    }

    line_count
}

pub fn walk_prepared_lines_raw<F>(prepared: &PreparedText, max_width: f64, mut on_line: F) -> usize
where
    F: FnMut(f64, usize, usize, usize, usize),
{
    if prepared.simple_line_walk_fast_path {
        walk_prepared_lines_simple(prepared, max_width, &mut on_line)
    } else {
        walk_prepared_lines_chunk(prepared, max_width, &mut on_line)
    }
}

pub fn walk_prepared_lines<F>(prepared: &PreparedText, max_width: f64, mut on_line: F) -> usize
where
    F: FnMut(InternalLayoutLine),
{
    walk_prepared_lines_raw(
        prepared,
        max_width,
        |width,
         start_segment_index,
         start_grapheme_index,
         end_segment_index,
         end_grapheme_index| {
            on_line(InternalLayoutLine {
                start_segment_index,
                start_grapheme_index,
                end_segment_index,
                end_grapheme_index,
                width,
            });
        },
    )
}

pub fn layout_next_line_range(
    prepared: &PreparedText,
    start: &LayoutCursor,
    max_width: f64,
) -> Option<InternalLayoutLine> {
    let mut cursor = *start;
    let (line_start, width) = step_line_internal(prepared, &mut cursor, max_width)?;
    Some(InternalLayoutLine {
        start_segment_index: line_start.segment_index,
        start_grapheme_index: line_start.grapheme_index,
        end_segment_index: cursor.segment_index,
        end_grapheme_index: cursor.grapheme_index,
        width,
    })
}

pub fn step_prepared_line_geometry(
    prepared: &PreparedText,
    cursor: &mut LayoutCursor,
    max_width: f64,
) -> Option<f64> {
    let (_, width) = step_line_internal(prepared, cursor, max_width)?;
    Some(width)
}

pub fn measure_prepared_line_geometry(prepared: &PreparedText, max_width: f64) -> LineStats {
    let mut line_count = 0usize;
    let mut max_line_width = 0.0;
    walk_prepared_lines_raw(prepared, max_width, |width, _, _, _, _| {
        line_count += 1;
        if width > max_line_width {
            max_line_width = width;
        }
    });

    LineStats {
        line_count,
        max_line_width,
    }
}

#[cfg(test)]
mod tests {
    use crate::layout::{LayoutCursor, prepare_with_segments};

    use super::{
        count_prepared_lines, measure_prepared_line_geometry, step_prepared_line_geometry,
    };

    #[test]
    fn counts_lines_for_wrapped_text() {
        let prepared = prepare_with_segments("Alpha beta gamma", "16px Test Sans", None);
        assert!(count_prepared_lines(&prepared, 60.0) >= 2);
    }

    #[test]
    fn step_line_geometry_advances_cursor() {
        let prepared = prepare_with_segments("Alpha beta gamma", "16px Test Sans", None);
        let mut cursor = LayoutCursor::default();
        let width = step_prepared_line_geometry(&prepared, &mut cursor, 80.0).expect("line width");
        assert!(width > 0.0);
        assert!(cursor.segment_index > 0 || cursor.grapheme_index > 0);
    }

    #[test]
    fn measures_line_stats() {
        let prepared = prepare_with_segments("Alpha beta gamma", "16px Test Sans", None);
        let stats = measure_prepared_line_geometry(&prepared, 80.0);
        assert!(stats.line_count > 0);
        assert!(stats.max_line_width > 0.0);
    }
}
