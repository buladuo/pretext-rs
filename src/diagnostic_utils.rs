use crate::{
    layout::PreparedTextWithSegments,
    measurement::{TextMeasurer, segment_graphemes},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiagnosticUnit {
    pub text: String,
    pub start: usize,
    pub end: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineContent {
    pub text: String,
    pub end: usize,
}

pub fn get_diagnostic_units(prepared: &PreparedTextWithSegments) -> Vec<DiagnosticUnit> {
    let mut units = Vec::new();
    let mut offset = 0usize;

    for (index, segment) in prepared.segments.iter().enumerate() {
        if prepared.breakable_fit_advances[index].is_some() {
            let mut local_offset = 0usize;
            for grapheme in segment_graphemes(segment) {
                let start = offset + local_offset;
                local_offset += grapheme.len();
                units.push(DiagnosticUnit {
                    text: grapheme,
                    start,
                    end: offset + local_offset,
                });
            }
        } else {
            units.push(DiagnosticUnit {
                text: segment.clone(),
                start: offset,
                end: offset + segment.len(),
            });
        }
        offset += segment.len();
    }

    units
}

pub fn get_line_content(text: &str, end: usize) -> LineContent {
    let trimmed = text.trim_end().to_string();
    LineContent {
        end: end.saturating_sub(text.len().saturating_sub(trimmed.len())),
        text: trimmed,
    }
}

pub fn format_break_context(text: &str, break_offset: usize, radius: usize) -> String {
    let start = break_offset.saturating_sub(radius);
    let end = (break_offset + radius).min(text.len());
    format!(
        "{}{}|{}{}",
        if start > 0 { "…" } else { "" },
        &text[start..break_offset],
        &text[break_offset..end],
        if end < text.len() { "…" } else { "" }
    )
}

pub fn measure_text_width(measurer: &dyn TextMeasurer, text: &str, font: &str) -> f64 {
    measurer.measure_text(text, font)
}

#[cfg(test)]
mod tests {
    use crate::{HeuristicTextMeasurer, layout::prepare_with_segments};

    use super::{format_break_context, get_diagnostic_units, get_line_content, measure_text_width};

    #[test]
    fn diagnostic_units_split_breakable_segments() {
        let prepared = prepare_with_segments("alpha beta", "16px Test Sans", None);
        let units = get_diagnostic_units(&prepared);
        assert!(!units.is_empty());
        assert!(units.iter().any(|unit| unit.text == "a"));
    }

    #[test]
    fn line_content_trims_trailing_whitespace() {
        assert_eq!(
            get_line_content("foo   ", 6),
            super::LineContent {
                text: "foo".into(),
                end: 3
            }
        );
    }

    #[test]
    fn break_context_inserts_marker() {
        assert_eq!(format_break_context("hello world", 5, 4), "…ello| wor…");
    }

    #[test]
    fn measurer_bridge_calls_trait() {
        let measurer = HeuristicTextMeasurer;
        assert!(measure_text_width(&measurer, "hello", "16px Test Sans") > 0.0);
    }
}
