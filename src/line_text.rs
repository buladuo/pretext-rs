use std::collections::HashMap;

use crate::{
    analysis::SegmentBreakKind, layout::PreparedTextWithSegments, measurement::segment_graphemes,
};

pub type LineTextCache = HashMap<usize, Vec<String>>;

fn get_segment_graphemes(
    segment_index: usize,
    segments: &[String],
    cache: &mut LineTextCache,
) -> Vec<String> {
    if let Some(graphemes) = cache.get(&segment_index) {
        return graphemes.clone();
    }

    let graphemes = segment_graphemes(&segments[segment_index]);
    cache.insert(segment_index, graphemes.clone());
    graphemes
}

fn line_has_discretionary_hyphen(
    kinds: &[SegmentBreakKind],
    start_segment_index: usize,
    start_grapheme_index: usize,
    end_segment_index: usize,
) -> bool {
    end_segment_index > 0
        && kinds[end_segment_index - 1] == SegmentBreakKind::SoftHyphen
        && !(start_segment_index == end_segment_index && start_grapheme_index > 0)
}

fn append_segment_grapheme_range(
    text: &mut String,
    graphemes: &[String],
    start_grapheme_index: usize,
    end_grapheme_index: usize,
) {
    for grapheme in graphemes
        .iter()
        .skip(start_grapheme_index)
        .take(end_grapheme_index.saturating_sub(start_grapheme_index))
    {
        text.push_str(grapheme);
    }
}

pub fn get_line_text_cache(_prepared: &PreparedTextWithSegments) -> LineTextCache {
    HashMap::new()
}

pub fn build_line_text_from_range(
    prepared: &PreparedTextWithSegments,
    cache: &mut LineTextCache,
    start_segment_index: usize,
    start_grapheme_index: usize,
    end_segment_index: usize,
    end_grapheme_index: usize,
) -> String {
    let mut text = String::new();
    let ends_with_discretionary_hyphen = line_has_discretionary_hyphen(
        prepared.kinds(),
        start_segment_index,
        start_grapheme_index,
        end_segment_index,
    );

    for i in start_segment_index..end_segment_index {
        if matches!(
            prepared.kinds()[i],
            SegmentBreakKind::SoftHyphen | SegmentBreakKind::HardBreak
        ) {
            continue;
        }

        if i == start_segment_index && start_grapheme_index > 0 {
            let graphemes = get_segment_graphemes(i, prepared.segments(), cache);
            append_segment_grapheme_range(
                &mut text,
                &graphemes,
                start_grapheme_index,
                graphemes.len(),
            );
        } else {
            text.push_str(&prepared.segments()[i]);
        }
    }

    if end_grapheme_index > 0 {
        if ends_with_discretionary_hyphen {
            text.push('-');
        }
        let graphemes = get_segment_graphemes(end_segment_index, prepared.segments(), cache);
        append_segment_grapheme_range(
            &mut text,
            &graphemes,
            if start_segment_index == end_segment_index {
                start_grapheme_index
            } else {
                0
            },
            end_grapheme_index,
        );
    } else if ends_with_discretionary_hyphen {
        text.push('-');
    }

    text
}

pub fn clear_line_text_caches() {}

#[cfg(test)]
mod tests {
    use crate::layout::{
        LayoutCursor, layout_next_line_range, materialize_line_range, prepare_with_segments,
    };

    #[test]
    fn materializes_soft_hyphen_breaks() {
        let prepared = prepare_with_segments("trans\u{00AD}atlantic", "16px Test Sans", None);
        let line = layout_next_line_range(&prepared, &LayoutCursor::default(), 40.0).expect("line");
        let materialized = materialize_line_range(&prepared, &line);
        assert!(!materialized.text.is_empty());
    }
}
