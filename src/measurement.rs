use std::sync::{Arc, OnceLock, RwLock};

use icu_segmenter::GraphemeClusterSegmenter;
use unicode_properties::emoji::{EmojiStatus, UnicodeEmoji};

use crate::analysis::is_cjk;

#[derive(Clone, Debug, PartialEq)]
pub struct SegmentMetrics {
    pub width: f64,
    pub contains_cjk: bool,
    pub emoji_count: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EngineProfile {
    pub line_fit_epsilon: f64,
    pub carry_cjk_after_closing_quote: bool,
    pub prefer_prefix_widths_for_breakable_runs: bool,
    pub prefer_early_soft_hyphen_break: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BreakableFitMode {
    SumGraphemes,
    SegmentPrefixes,
    PairContext,
}

pub trait TextMeasurer: Send + Sync {
    fn measure_text(&self, text: &str, font: &str) -> f64;
}

#[derive(Clone, Debug, Default)]
pub struct HeuristicTextMeasurer;

impl HeuristicTextMeasurer {
    fn parse_font_size(font: &str) -> f64 {
        parse_font_size(font)
    }

    fn is_punctuation(ch: char) -> bool {
        matches!(
            ch,
            '.' | ','
                | '!'
                | '?'
                | ';'
                | ':'
                | '%'
                | ')'
                | ']'
                | '}'
                | '\''
                | '"'
                | '”'
                | '’'
                | '»'
                | '›'
                | '…'
                | '—'
                | '-'
        )
    }

    fn is_decimal_digit(ch: char) -> bool {
        ch.is_ascii_digit() || ch.to_digit(10).is_some()
    }

    fn has_emoji_presentation(ch: char) -> bool {
        matches!(
            ch.emoji_status(),
            EmojiStatus::EmojiPresentation
                | EmojiStatus::EmojiPresentationAndModifierBase
                | EmojiStatus::EmojiPresentationAndEmojiComponent
                | EmojiStatus::EmojiPresentationAndModifierAndEmojiComponent
        )
    }

    fn is_emoji_like(ch: char) -> bool {
        ch == '\u{FE0F}' || Self::has_emoji_presentation(ch)
    }
}

impl TextMeasurer for HeuristicTextMeasurer {
    fn measure_text(&self, text: &str, font: &str) -> f64 {
        let font_size = Self::parse_font_size(font);
        let mut width = 0.0;
        let mut previous_was_decimal_digit = false;

        for ch in text.chars() {
            if ch == ' ' {
                width += font_size * 0.33;
                previous_was_decimal_digit = false;
            } else if ch == '\t' {
                width += font_size * 1.32;
                previous_was_decimal_digit = false;
            } else if Self::is_emoji_like(ch) {
                width += font_size;
                previous_was_decimal_digit = false;
            } else if Self::is_decimal_digit(ch) {
                width += font_size
                    * if previous_was_decimal_digit {
                        0.48
                    } else {
                        0.52
                    };
                previous_was_decimal_digit = true;
            } else if is_cjk(&ch.to_string()) {
                width += font_size;
                previous_was_decimal_digit = false;
            } else if Self::is_punctuation(ch) {
                width += font_size * 0.4;
                previous_was_decimal_digit = false;
            } else {
                width += font_size * 0.6;
                previous_was_decimal_digit = false;
            }
        }

        width
    }
}

fn measurer_lock() -> &'static RwLock<Arc<dyn TextMeasurer>> {
    static DEFAULT_MEASURER: OnceLock<RwLock<Arc<dyn TextMeasurer>>> = OnceLock::new();
    DEFAULT_MEASURER.get_or_init(|| RwLock::new(Arc::new(HeuristicTextMeasurer)))
}

pub fn set_text_measurer(measurer: Arc<dyn TextMeasurer>) {
    let lock = measurer_lock();
    let mut guard = lock.write().expect("text measurer lock poisoned");
    *guard = measurer;
}

pub fn get_engine_profile() -> EngineProfile {
    EngineProfile {
        line_fit_epsilon: 0.005,
        carry_cjk_after_closing_quote: false,
        prefer_prefix_widths_for_breakable_runs: false,
        prefer_early_soft_hyphen_break: false,
    }
}

pub fn parse_font_size(font: &str) -> f64 {
    let bytes = font.as_bytes();
    for i in 0..bytes.len() {
        let ch = bytes[i] as char;
        if ch.is_ascii_digit() {
            let start = i;
            let mut end = i + 1;
            let mut j = i + 1;
            while j < bytes.len() {
                let next = bytes[j] as char;
                if next.is_ascii_digit() || next == '.' {
                    end = j + 1;
                    j += 1;
                    continue;
                }
                break;
            }
            let suffix = &font[end..];
            if suffix.trim_start().starts_with("px") {
                let slice = &font[start..end];
                return slice.parse::<f64>().unwrap_or(16.0);
            }
        }
    }

    16.0
}

pub fn text_may_contain_emoji(text: &str) -> bool {
    text.chars().any(|ch| {
        ch == '\u{FE0F}'
            || ch == '\u{20E3}'
            || matches!(ch, '\u{1F1E6}'..='\u{1F1FF}')
            || HeuristicTextMeasurer::has_emoji_presentation(ch)
    })
}

pub fn get_segment_metrics(seg: &str, font: &str) -> SegmentMetrics {
    let measurer = measurer_lock()
        .read()
        .expect("text measurer lock poisoned")
        .clone();
    SegmentMetrics {
        width: measurer.measure_text(seg, font),
        contains_cjk: is_cjk(seg),
        emoji_count: None,
    }
}

fn is_emoji_grapheme(grapheme: &str) -> bool {
    grapheme
        .chars()
        .any(|ch| ch == '\u{FE0F}' || HeuristicTextMeasurer::has_emoji_presentation(ch))
}

fn count_emoji_graphemes(text: &str) -> usize {
    segment_graphemes(text)
        .iter()
        .filter(|grapheme| is_emoji_grapheme(grapheme))
        .count()
}

pub fn get_corrected_segment_width(
    seg: &str,
    metrics: &mut SegmentMetrics,
    emoji_correction: f64,
) -> f64 {
    if emoji_correction == 0.0 {
        return metrics.width;
    }

    let emoji_count = *metrics
        .emoji_count
        .get_or_insert_with(|| count_emoji_graphemes(seg));
    metrics.width - emoji_count as f64 * emoji_correction
}

pub fn segment_graphemes(text: &str) -> Vec<String> {
    let segmenter = GraphemeClusterSegmenter::new();
    let boundaries: Vec<usize> = segmenter.segment_str(text).collect();
    if boundaries.len() <= 1 {
        return if text.is_empty() {
            Vec::new()
        } else {
            vec![text.to_string()]
        };
    }

    let mut graphemes = Vec::with_capacity(boundaries.len().saturating_sub(1));
    for window in boundaries.windows(2) {
        let start = window[0];
        let end = window[1];
        graphemes.push(text[start..end].to_string());
    }
    graphemes
}

pub fn get_segment_grapheme_widths(
    seg: &str,
    font: &str,
    emoji_correction: f64,
) -> Option<Vec<f64>> {
    let graphemes = segment_graphemes(seg);
    if graphemes.len() <= 1 {
        return None;
    }

    let mut widths = Vec::with_capacity(graphemes.len());
    for grapheme in graphemes {
        let mut metrics = get_segment_metrics(&grapheme, font);
        widths.push(get_corrected_segment_width(
            &grapheme,
            &mut metrics,
            emoji_correction,
        ));
    }
    Some(widths)
}

pub fn get_segment_breakable_fit_advances(
    seg: &str,
    font: &str,
    emoji_correction: f64,
    mode: BreakableFitMode,
) -> Option<Vec<f64>> {
    let graphemes = segment_graphemes(seg);
    if graphemes.len() <= 1 {
        return None;
    }

    match mode {
        BreakableFitMode::SumGraphemes => {
            let mut advances = Vec::with_capacity(graphemes.len());
            for grapheme in &graphemes {
                let mut metrics = get_segment_metrics(grapheme, font);
                advances.push(get_corrected_segment_width(
                    grapheme,
                    &mut metrics,
                    emoji_correction,
                ));
            }
            Some(advances)
        }
        BreakableFitMode::PairContext => {
            let mut advances = Vec::with_capacity(graphemes.len());
            let mut previous_grapheme: Option<&str> = None;
            let mut previous_width = 0.0;

            for grapheme in &graphemes {
                let mut grapheme_metrics = get_segment_metrics(grapheme, font);
                let current_width =
                    get_corrected_segment_width(grapheme, &mut grapheme_metrics, emoji_correction);

                if let Some(previous) = previous_grapheme {
                    let pair = format!("{previous}{grapheme}");
                    let mut pair_metrics = get_segment_metrics(&pair, font);
                    advances.push(
                        get_corrected_segment_width(&pair, &mut pair_metrics, emoji_correction)
                            - previous_width,
                    );
                } else {
                    advances.push(current_width);
                }

                previous_grapheme = Some(grapheme.as_str());
                previous_width = current_width;
            }

            Some(advances)
        }
        BreakableFitMode::SegmentPrefixes => {
            let mut advances = Vec::with_capacity(graphemes.len());
            let mut prefix = String::new();
            let mut prefix_width = 0.0;

            for grapheme in &graphemes {
                prefix.push_str(grapheme);
                let mut prefix_metrics = get_segment_metrics(&prefix, font);
                let next_prefix_width =
                    get_corrected_segment_width(&prefix, &mut prefix_metrics, emoji_correction);
                advances.push(next_prefix_width - prefix_width);
                prefix_width = next_prefix_width;
            }

            Some(advances)
        }
    }
}

pub fn clear_measurement_caches() {}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::{
        BreakableFitMode, HeuristicTextMeasurer, TextMeasurer, get_segment_breakable_fit_advances,
        parse_font_size, segment_graphemes, set_text_measurer,
    };

    #[test]
    fn parses_font_size() {
        assert_eq!(parse_font_size("16px Inter"), 16.0);
        assert_eq!(parse_font_size("700 18.5px Test Sans"), 18.5);
        assert_eq!(parse_font_size("serif"), 16.0);
    }

    #[test]
    fn grapheme_segmentation_keeps_joined_emoji() {
        let graphemes = segment_graphemes("A👨‍👩‍👧‍👦B");
        assert_eq!(graphemes, vec!["A", "👨‍👩‍👧‍👦", "B"]);
    }

    #[test]
    fn pair_context_advances_preserve_length() {
        let advances = get_segment_breakable_fit_advances(
            "1234",
            "16px Test Sans",
            0.0,
            BreakableFitMode::PairContext,
        )
        .expect("pair context advances");
        assert_eq!(advances.len(), 4);
    }

    #[test]
    fn measurer_can_be_replaced() {
        #[derive(Debug)]
        struct FixedMeasurer;

        impl TextMeasurer for FixedMeasurer {
            fn measure_text(&self, text: &str, _font: &str) -> f64 {
                text.chars().count() as f64
            }
        }

        set_text_measurer(Arc::new(FixedMeasurer));
        let advances = get_segment_breakable_fit_advances(
            "rust",
            "16px Test Sans",
            0.0,
            BreakableFitMode::SumGraphemes,
        )
        .expect("sum advances");
        assert_eq!(advances, vec![1.0, 1.0, 1.0, 1.0]);

        set_text_measurer(Arc::new(HeuristicTextMeasurer));
    }
}
