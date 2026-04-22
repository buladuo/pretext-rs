use std::sync::{OnceLock, RwLock};

use icu_segmenter::{
    WordSegmenter,
    options::{WordBreakInvariantOptions, WordType},
};
use regex::Regex;
use unicode_properties::general_category::{GeneralCategory, UnicodeGeneralCategory};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum WhiteSpaceMode {
    #[default]
    Normal,
    PreWrap,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum WordBreakMode {
    #[default]
    Normal,
    KeepAll,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SegmentBreakKind {
    Text,
    Space,
    PreservedSpace,
    Tab,
    Glue,
    ZeroWidthBreak,
    SoftHyphen,
    HardBreak,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct SegmentationPiece {
    text: String,
    is_word_like: bool,
    kind: SegmentBreakKind,
    start: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MergedSegmentation {
    pub len: usize,
    pub texts: Vec<String>,
    pub is_word_like: Vec<bool>,
    pub kinds: Vec<SegmentBreakKind>,
    pub starts: Vec<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AnalysisChunk {
    pub start_segment_index: usize,
    pub end_segment_index: usize,
    pub consumed_end_segment_index: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextAnalysis {
    pub normalized: String,
    pub chunks: Vec<AnalysisChunk>,
    pub len: usize,
    pub texts: Vec<String>,
    pub is_word_like: Vec<bool>,
    pub kinds: Vec<SegmentBreakKind>,
    pub starts: Vec<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AnalysisProfile {
    pub carry_cjk_after_closing_quote: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct WhiteSpaceProfile {
    mode: WhiteSpaceMode,
    preserve_ordinary_spaces: bool,
    preserve_hard_breaks: bool,
}

#[derive(Clone, Copy, Debug)]
struct WordSegment<'a> {
    segment: &'a str,
    is_word_like: bool,
    index: usize,
}

fn analysis_locale_lock() -> &'static RwLock<Option<String>> {
    static ANALYSIS_LOCALE: OnceLock<RwLock<Option<String>>> = OnceLock::new();
    ANALYSIS_LOCALE.get_or_init(|| RwLock::new(None))
}

fn arabic_script_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\p{Script=Arabic}").expect("valid Arabic script regex"))
}

fn grapheme_code_points(text: &str) -> impl DoubleEndedIterator<Item = char> + '_ {
    text.chars()
}

fn get_white_space_profile(white_space: Option<WhiteSpaceMode>) -> WhiteSpaceProfile {
    let mode = white_space.unwrap_or(WhiteSpaceMode::Normal);
    match mode {
        WhiteSpaceMode::PreWrap => WhiteSpaceProfile {
            mode,
            preserve_ordinary_spaces: true,
            preserve_hard_breaks: true,
        },
        WhiteSpaceMode::Normal => WhiteSpaceProfile {
            mode,
            preserve_ordinary_spaces: false,
            preserve_hard_breaks: false,
        },
    }
}

pub fn normalize_whitespace_normal(text: &str) -> String {
    let mut normalized = String::new();
    let mut pending_space = false;

    for ch in text.chars() {
        if matches!(ch, ' ' | '\t' | '\n' | '\r' | '\u{000C}') {
            pending_space = true;
            continue;
        }

        if pending_space && !normalized.is_empty() {
            normalized.push(' ');
        }
        pending_space = false;
        normalized.push(ch);
    }

    normalized
}

fn normalize_whitespace_pre_wrap(text: &str) -> String {
    let mut normalized = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();

    while let Some(ch) = chars.next() {
        if ch == '\r' {
            if chars.peek() == Some(&'\n') {
                chars.next();
            }
            normalized.push('\n');
            continue;
        }

        if ch == '\u{000C}' {
            normalized.push('\n');
            continue;
        }

        normalized.push(ch);
    }

    normalized
}

pub fn clear_analysis_caches() {}

pub fn set_analysis_locale(locale: Option<&str>) {
    let mut guard = analysis_locale_lock()
        .write()
        .expect("analysis locale lock poisoned");
    *guard = locale.and_then(|value| {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        }
    });
}

fn contains_arabic_script(text: &str) -> bool {
    arabic_script_re().is_match(text)
}

fn is_combining_mark(ch: char) -> bool {
    matches!(
        ch.general_category(),
        GeneralCategory::NonspacingMark
            | GeneralCategory::SpacingMark
            | GeneralCategory::EnclosingMark
    )
}

fn is_decimal_digit(ch: char) -> bool {
    matches!(ch.general_category(), GeneralCategory::DecimalNumber)
}

fn is_cjk_code_point(code_point: u32) -> bool {
    matches!(
        code_point,
        0x4E00..=0x9FFF
            | 0x3400..=0x4DBF
            | 0x20000..=0x2A6DF
            | 0x2A700..=0x2B73F
            | 0x2B740..=0x2B81F
            | 0x2B820..=0x2CEAF
            | 0x2CEB0..=0x2EBEF
            | 0x2EBF0..=0x2EE5D
            | 0x2F800..=0x2FA1F
            | 0x30000..=0x3134F
            | 0x31350..=0x323AF
            | 0x323B0..=0x33479
            | 0xF900..=0xFAFF
            | 0x3000..=0x303F
            | 0x3040..=0x309F
            | 0x30A0..=0x30FF
            | 0x3130..=0x318F
            | 0xAC00..=0xD7AF
            | 0xFF00..=0xFFEF
    )
}

pub fn is_cjk(text: &str) -> bool {
    text.chars().any(|ch| is_cjk_code_point(ch as u32))
}

fn ends_with_line_start_prohibited_text(text: &str) -> bool {
    last_code_point(text)
        .map(|ch| is_kinsoku_start_char(ch) || is_left_sticky_punctuation_char(ch))
        .unwrap_or(false)
}

fn is_keep_all_glue_char(ch: char) -> bool {
    matches!(ch, '\u{00A0}' | '\u{202F}' | '\u{2060}' | '\u{FEFF}')
}

fn contains_cjk_text(text: &str) -> bool {
    is_cjk(text)
}

fn ends_with_keep_all_glue_text(text: &str) -> bool {
    last_code_point(text)
        .map(is_keep_all_glue_char)
        .unwrap_or(false)
}

pub fn can_continue_keep_all_text_run(previous_text: &str) -> bool {
    !ends_with_line_start_prohibited_text(previous_text)
        && !ends_with_keep_all_glue_text(previous_text)
}

pub fn is_kinsoku_start_char(ch: char) -> bool {
    matches!(
        ch,
        '\u{FF0C}'
            | '\u{FF0E}'
            | '\u{FF01}'
            | '\u{FF1A}'
            | '\u{FF1B}'
            | '\u{FF1F}'
            | '\u{3001}'
            | '\u{3002}'
            | '\u{30FB}'
            | '\u{FF09}'
            | '\u{3015}'
            | '\u{3009}'
            | '\u{300B}'
            | '\u{300D}'
            | '\u{300F}'
            | '\u{3011}'
            | '\u{3017}'
            | '\u{3019}'
            | '\u{301B}'
            | '\u{30FC}'
            | '\u{3005}'
            | '\u{303B}'
            | '\u{309D}'
            | '\u{309E}'
            | '\u{30FD}'
            | '\u{30FE}'
    )
}

pub fn is_kinsoku_end_char(ch: char) -> bool {
    matches!(
        ch,
        '"' | '('
            | '['
            | '{'
            | '“'
            | '‘'
            | '«'
            | '‹'
            | '\u{FF08}'
            | '\u{3014}'
            | '\u{3008}'
            | '\u{300A}'
            | '\u{300C}'
            | '\u{300E}'
            | '\u{3010}'
            | '\u{3016}'
            | '\u{3018}'
            | '\u{301A}'
    )
}

fn is_forward_sticky_glue_char(ch: char) -> bool {
    matches!(ch, '\'' | '’')
}

pub fn is_left_sticky_punctuation_char(ch: char) -> bool {
    matches!(
        ch,
        '.' | ','
            | '!'
            | '?'
            | ':'
            | ';'
            | '\u{060C}'
            | '\u{061B}'
            | '\u{061F}'
            | '\u{0964}'
            | '\u{0965}'
            | '\u{104A}'
            | '\u{104B}'
            | '\u{104C}'
            | '\u{104D}'
            | '\u{104F}'
            | ')'
            | ']'
            | '}'
            | '%'
            | '"'
            | '”'
            | '’'
            | '»'
            | '›'
            | '…'
    )
}

fn is_arabic_no_space_trailing_punctuation(ch: char) -> bool {
    matches!(ch, ':' | '.' | '\u{060C}' | '\u{061B}')
}

fn is_myanmar_medial_glue_char(ch: char) -> bool {
    ch == '\u{104F}'
}

fn is_closing_quote_char(ch: char) -> bool {
    matches!(
        ch,
        '”' | '’'
            | '»'
            | '›'
            | '\u{300D}'
            | '\u{300F}'
            | '\u{3011}'
            | '\u{300B}'
            | '\u{3009}'
            | '\u{3015}'
            | '\u{FF09}'
    )
}

fn is_left_sticky_punctuation_segment(segment: &str) -> bool {
    if is_escaped_quote_cluster_segment(segment) {
        return true;
    }

    let mut saw_punctuation = false;
    for ch in segment.chars() {
        if is_left_sticky_punctuation_char(ch) {
            saw_punctuation = true;
            continue;
        }
        if saw_punctuation && is_combining_mark(ch) {
            continue;
        }
        return false;
    }

    saw_punctuation
}

fn is_cjk_line_start_prohibited_segment(segment: &str) -> bool {
    !segment.is_empty()
        && segment
            .chars()
            .all(|ch| is_kinsoku_start_char(ch) || is_left_sticky_punctuation_char(ch))
}

fn is_forward_sticky_cluster_segment(segment: &str) -> bool {
    if is_escaped_quote_cluster_segment(segment) {
        return true;
    }

    !segment.is_empty()
        && segment.chars().all(|ch| {
            is_kinsoku_end_char(ch) || is_forward_sticky_glue_char(ch) || is_combining_mark(ch)
        })
}

fn is_escaped_quote_cluster_segment(segment: &str) -> bool {
    let mut saw_quote = false;
    for ch in segment.chars() {
        if ch == '\\' || is_combining_mark(ch) {
            continue;
        }
        if is_kinsoku_end_char(ch)
            || is_left_sticky_punctuation_char(ch)
            || is_forward_sticky_glue_char(ch)
        {
            saw_quote = true;
            continue;
        }
        return false;
    }
    saw_quote
}

fn last_code_point(text: &str) -> Option<char> {
    grapheme_code_points(text).next_back()
}

fn split_trailing_forward_sticky_cluster(text: &str) -> Option<(String, String)> {
    let chars: Vec<char> = text.chars().collect();
    let mut split_index = chars.len();

    while split_index > 0 {
        let ch = chars[split_index - 1];
        if is_combining_mark(ch) {
            split_index -= 1;
            continue;
        }
        if is_kinsoku_end_char(ch) || is_forward_sticky_glue_char(ch) {
            split_index -= 1;
            continue;
        }
        break;
    }

    if split_index == 0 || split_index == chars.len() {
        return None;
    }

    Some((
        chars[..split_index].iter().collect(),
        chars[split_index..].iter().collect(),
    ))
}

fn get_repeatable_single_char_run_char(
    text: &str,
    is_word_like: bool,
    kind: SegmentBreakKind,
) -> Option<char> {
    if kind == SegmentBreakKind::Text && !is_word_like {
        let mut chars = text.chars();
        if let (Some(ch), None) = (chars.next(), chars.next()) {
            if ch != '-' && ch != '—' {
                return Some(ch);
            }
        }
    }
    None
}

fn materialize_deferred_single_char_run(
    texts: &mut [String],
    chars: &[Option<char>],
    lengths: &[usize],
    index: usize,
) -> String {
    let Some(ch) = chars[index] else {
        return texts[index].clone();
    };

    let current = &texts[index];
    if current.chars().count() == lengths[index] {
        return current.clone();
    }

    let materialized = ch.to_string().repeat(lengths[index]);
    texts[index] = materialized.clone();
    materialized
}

fn has_arabic_no_space_punctuation(contains_arabic: bool, last_code_point: Option<char>) -> bool {
    contains_arabic
        && last_code_point
            .map(is_arabic_no_space_trailing_punctuation)
            .unwrap_or(false)
}

fn ends_with_myanmar_medial_glue(segment: &str) -> bool {
    last_code_point(segment)
        .map(is_myanmar_medial_glue_char)
        .unwrap_or(false)
}

fn split_leading_space_and_marks(segment: &str) -> Option<(String, String)> {
    let mut chars = segment.chars();
    if chars.next()? != ' ' {
        return None;
    }
    let marks: String = chars.collect();
    if !marks.is_empty() && marks.chars().all(is_combining_mark) {
        return Some((" ".to_string(), marks));
    }
    None
}

pub fn ends_with_closing_quote(text: &str) -> bool {
    for ch in text.chars().rev() {
        if is_closing_quote_char(ch) {
            return true;
        }
        if !is_left_sticky_punctuation_char(ch) {
            return false;
        }
    }
    false
}

fn classify_segment_break_char(
    ch: char,
    white_space_profile: WhiteSpaceProfile,
) -> SegmentBreakKind {
    if white_space_profile.preserve_ordinary_spaces || white_space_profile.preserve_hard_breaks {
        if ch == ' ' {
            return SegmentBreakKind::PreservedSpace;
        }
        if ch == '\t' {
            return SegmentBreakKind::Tab;
        }
        if white_space_profile.preserve_hard_breaks && ch == '\n' {
            return SegmentBreakKind::HardBreak;
        }
    }

    match ch {
        ' ' => SegmentBreakKind::Space,
        '\u{00A0}' | '\u{202F}' | '\u{2060}' | '\u{FEFF}' => SegmentBreakKind::Glue,
        '\u{200B}' => SegmentBreakKind::ZeroWidthBreak,
        '\u{00AD}' => SegmentBreakKind::SoftHyphen,
        _ => SegmentBreakKind::Text,
    }
}

fn is_break_char(ch: char) -> bool {
    matches!(
        ch,
        ' ' | '\t'
            | '\n'
            | '\u{00A0}'
            | '\u{00AD}'
            | '\u{200B}'
            | '\u{202F}'
            | '\u{2060}'
            | '\u{FEFF}'
    )
}

fn join_text_parts(parts: &[String]) -> String {
    if parts.len() == 1 {
        return parts[0].clone();
    }
    parts.concat()
}

fn join_reversed_prefix_parts(prefix_parts: &[String], tail: &str) -> String {
    let mut parts = Vec::with_capacity(prefix_parts.len() + 1);
    for part in prefix_parts.iter().rev() {
        parts.push(part.clone());
    }
    parts.push(tail.to_string());
    join_text_parts(&parts)
}

fn split_segment_by_break_kind(
    segment: &str,
    is_word_like: bool,
    start: usize,
    white_space_profile: WhiteSpaceProfile,
) -> Vec<SegmentationPiece> {
    if !segment.chars().any(is_break_char) {
        return vec![SegmentationPiece {
            text: segment.to_string(),
            is_word_like,
            kind: SegmentBreakKind::Text,
            start,
        }];
    }

    let mut pieces = Vec::new();
    let mut current_kind: Option<SegmentBreakKind> = None;
    let mut current_text_parts = Vec::new();
    let mut current_start = start;
    let mut current_word_like = false;
    let mut offset = 0;

    for ch in segment.chars() {
        let kind = classify_segment_break_char(ch, white_space_profile);
        let word_like = kind == SegmentBreakKind::Text && is_word_like;

        if let Some(existing_kind) = current_kind {
            if kind == existing_kind && word_like == current_word_like {
                current_text_parts.push(ch.to_string());
                offset += ch.len_utf8();
                continue;
            }

            pieces.push(SegmentationPiece {
                text: join_text_parts(&current_text_parts),
                is_word_like: current_word_like,
                kind: existing_kind,
                start: current_start,
            });
        }

        current_kind = Some(kind);
        current_text_parts = vec![ch.to_string()];
        current_start = start + offset;
        current_word_like = word_like;
        offset += ch.len_utf8();
    }

    if let Some(kind) = current_kind {
        pieces.push(SegmentationPiece {
            text: join_text_parts(&current_text_parts),
            is_word_like: current_word_like,
            kind,
            start: current_start,
        });
    }

    pieces
}

fn is_text_run_boundary(kind: SegmentBreakKind) -> bool {
    matches!(
        kind,
        SegmentBreakKind::Space
            | SegmentBreakKind::PreservedSpace
            | SegmentBreakKind::ZeroWidthBreak
            | SegmentBreakKind::HardBreak
    )
}

fn is_url_scheme_segment(text: &str) -> bool {
    let Some(stripped) = text.strip_suffix(':') else {
        return false;
    };

    let mut chars = stripped.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !first.is_ascii_alphabetic() {
        return false;
    }
    chars.all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '+' | '.' | '-'))
}

fn is_url_like_run_start(segmentation: &MergedSegmentation, index: usize) -> bool {
    let text = &segmentation.texts[index];
    text.starts_with("www.")
        || (is_url_scheme_segment(text)
            && index + 1 < segmentation.len
            && segmentation.kinds[index + 1] == SegmentBreakKind::Text
            && segmentation.texts[index + 1] == "//")
}

fn is_url_query_boundary_segment(text: &str) -> bool {
    text.contains('?') && (text.contains("://") || text.starts_with("www."))
}

fn compact_segmentation_parts(
    texts: &mut Vec<String>,
    is_word_like: &mut Vec<bool>,
    kinds: &mut Vec<SegmentBreakKind>,
    starts: &mut Vec<usize>,
) -> usize {
    let mut compact_len = 0;
    for read in 0..texts.len() {
        if texts[read].is_empty() {
            continue;
        }
        if compact_len != read {
            texts[compact_len] = texts[read].clone();
            is_word_like[compact_len] = is_word_like[read];
            kinds[compact_len] = kinds[read];
            starts[compact_len] = starts[read];
        }
        compact_len += 1;
    }

    texts.truncate(compact_len);
    is_word_like.truncate(compact_len);
    kinds.truncate(compact_len);
    starts.truncate(compact_len);
    compact_len
}

fn merge_url_like_runs(segmentation: MergedSegmentation) -> MergedSegmentation {
    let mut texts = segmentation.texts.clone();
    let mut is_word_like = segmentation.is_word_like.clone();
    let mut kinds = segmentation.kinds.clone();
    let mut starts = segmentation.starts.clone();

    for i in 0..segmentation.len {
        if kinds[i] != SegmentBreakKind::Text || !is_url_like_run_start(&segmentation, i) {
            continue;
        }

        let mut merged_parts = vec![texts[i].clone()];
        let mut j = i + 1;
        while j < segmentation.len && !is_text_run_boundary(kinds[j]) {
            merged_parts.push(texts[j].clone());
            is_word_like[i] = true;
            let ends_query_prefix = texts[j].contains('?');
            kinds[j] = SegmentBreakKind::Text;
            texts[j].clear();
            j += 1;
            if ends_query_prefix {
                break;
            }
        }
        texts[i] = join_text_parts(&merged_parts);
    }

    let compact_len =
        compact_segmentation_parts(&mut texts, &mut is_word_like, &mut kinds, &mut starts);
    MergedSegmentation {
        len: compact_len,
        texts,
        is_word_like,
        kinds,
        starts,
    }
}

fn merge_url_query_runs(segmentation: MergedSegmentation) -> MergedSegmentation {
    let mut texts = Vec::new();
    let mut is_word_like = Vec::new();
    let mut kinds = Vec::new();
    let mut starts = Vec::new();

    let mut i = 0;
    while i < segmentation.len {
        let text = segmentation.texts[i].clone();
        texts.push(text.clone());
        is_word_like.push(segmentation.is_word_like[i]);
        kinds.push(segmentation.kinds[i]);
        starts.push(segmentation.starts[i]);

        if is_url_query_boundary_segment(&text) {
            let next_index = i + 1;
            if next_index < segmentation.len
                && !is_text_run_boundary(segmentation.kinds[next_index])
            {
                let query_start = segmentation.starts[next_index];
                let mut query_parts = Vec::new();
                let mut j = next_index;
                while j < segmentation.len && !is_text_run_boundary(segmentation.kinds[j]) {
                    query_parts.push(segmentation.texts[j].clone());
                    j += 1;
                }

                if !query_parts.is_empty() {
                    texts.push(join_text_parts(&query_parts));
                    is_word_like.push(true);
                    kinds.push(SegmentBreakKind::Text);
                    starts.push(query_start);
                    i = j;
                    continue;
                }
            }
        }

        i += 1;
    }

    MergedSegmentation {
        len: texts.len(),
        texts,
        is_word_like,
        kinds,
        starts,
    }
}

fn is_numeric_joiner_char(ch: char) -> bool {
    matches!(
        ch,
        ':' | '-' | '/' | '×' | ',' | '.' | '+' | '\u{2013}' | '\u{2014}'
    )
}

fn segment_contains_decimal_digit(text: &str) -> bool {
    text.chars().any(is_decimal_digit)
}

pub fn is_numeric_run_segment(text: &str) -> bool {
    !text.is_empty()
        && text
            .chars()
            .all(|ch| is_decimal_digit(ch) || is_numeric_joiner_char(ch))
}

fn merge_numeric_runs(segmentation: MergedSegmentation) -> MergedSegmentation {
    let mut texts = Vec::new();
    let mut is_word_like = Vec::new();
    let mut kinds = Vec::new();
    let mut starts = Vec::new();

    let mut i = 0;
    while i < segmentation.len {
        let text = &segmentation.texts[i];
        let kind = segmentation.kinds[i];

        if kind == SegmentBreakKind::Text
            && is_numeric_run_segment(text)
            && segment_contains_decimal_digit(text)
        {
            let mut merged_parts = vec![text.clone()];
            let mut j = i + 1;
            while j < segmentation.len
                && segmentation.kinds[j] == SegmentBreakKind::Text
                && is_numeric_run_segment(&segmentation.texts[j])
            {
                merged_parts.push(segmentation.texts[j].clone());
                j += 1;
            }

            texts.push(join_text_parts(&merged_parts));
            is_word_like.push(true);
            kinds.push(SegmentBreakKind::Text);
            starts.push(segmentation.starts[i]);
            i = j;
            continue;
        }

        texts.push(text.clone());
        is_word_like.push(segmentation.is_word_like[i]);
        kinds.push(kind);
        starts.push(segmentation.starts[i]);
        i += 1;
    }

    MergedSegmentation {
        len: texts.len(),
        texts,
        is_word_like,
        kinds,
        starts,
    }
}

fn is_ascii_punctuation_chain_segment(text: &str) -> bool {
    let mut seen_base = false;
    let mut in_trailing = false;

    for ch in text.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            if in_trailing {
                return false;
            }
            seen_base = true;
            continue;
        }
        if matches!(ch, ',' | ':' | ';') {
            if !seen_base {
                return false;
            }
            in_trailing = true;
            continue;
        }
        return false;
    }

    seen_base
}

fn has_trailing_ascii_punctuation_chain_joiners(text: &str) -> bool {
    let mut seen = false;
    for ch in text.chars().rev() {
        if matches!(ch, ',' | ':' | ';') {
            seen = true;
            continue;
        }
        break;
    }
    seen
}

fn merge_ascii_punctuation_chains(segmentation: MergedSegmentation) -> MergedSegmentation {
    let mut texts = Vec::new();
    let mut is_word_like = Vec::new();
    let mut kinds = Vec::new();
    let mut starts = Vec::new();

    let mut i = 0;
    while i < segmentation.len {
        let text = &segmentation.texts[i];
        let kind = segmentation.kinds[i];
        let word_like = segmentation.is_word_like[i];

        if kind == SegmentBreakKind::Text && word_like && is_ascii_punctuation_chain_segment(text) {
            let mut merged_parts = vec![text.clone()];
            let mut ends_with_joiners = has_trailing_ascii_punctuation_chain_joiners(text);
            let mut j = i + 1;

            while ends_with_joiners
                && j < segmentation.len
                && segmentation.kinds[j] == SegmentBreakKind::Text
                && segmentation.is_word_like[j]
                && is_ascii_punctuation_chain_segment(&segmentation.texts[j])
            {
                let next_text = segmentation.texts[j].clone();
                merged_parts.push(next_text.clone());
                ends_with_joiners = has_trailing_ascii_punctuation_chain_joiners(&next_text);
                j += 1;
            }

            texts.push(join_text_parts(&merged_parts));
            is_word_like.push(true);
            kinds.push(SegmentBreakKind::Text);
            starts.push(segmentation.starts[i]);
            i = j;
            continue;
        }

        texts.push(text.clone());
        is_word_like.push(word_like);
        kinds.push(kind);
        starts.push(segmentation.starts[i]);
        i += 1;
    }

    MergedSegmentation {
        len: texts.len(),
        texts,
        is_word_like,
        kinds,
        starts,
    }
}

fn split_hyphenated_numeric_runs(segmentation: MergedSegmentation) -> MergedSegmentation {
    let mut texts = Vec::new();
    let mut is_word_like = Vec::new();
    let mut kinds = Vec::new();
    let mut starts = Vec::new();

    for i in 0..segmentation.len {
        let text = &segmentation.texts[i];
        if segmentation.kinds[i] == SegmentBreakKind::Text && text.contains('-') {
            let parts: Vec<&str> = text.split('-').collect();
            let mut should_split = parts.len() > 1;

            for part in &parts {
                if !should_split {
                    break;
                }
                if part.is_empty()
                    || !segment_contains_decimal_digit(part)
                    || !is_numeric_run_segment(part)
                {
                    should_split = false;
                }
            }

            if should_split {
                let mut offset = 0;
                for (part_index, part) in parts.iter().enumerate() {
                    let split_text = if part_index + 1 < parts.len() {
                        format!("{part}-")
                    } else {
                        (*part).to_string()
                    };
                    texts.push(split_text.clone());
                    is_word_like.push(true);
                    kinds.push(SegmentBreakKind::Text);
                    starts.push(segmentation.starts[i] + offset);
                    offset += split_text.len();
                }
                continue;
            }
        }

        texts.push(text.clone());
        is_word_like.push(segmentation.is_word_like[i]);
        kinds.push(segmentation.kinds[i]);
        starts.push(segmentation.starts[i]);
    }

    MergedSegmentation {
        len: texts.len(),
        texts,
        is_word_like,
        kinds,
        starts,
    }
}

fn merge_glue_connected_text_runs(segmentation: MergedSegmentation) -> MergedSegmentation {
    let mut texts = Vec::new();
    let mut is_word_like = Vec::new();
    let mut kinds = Vec::new();
    let mut starts = Vec::new();

    let mut read = 0;
    while read < segmentation.len {
        let mut text_parts = vec![segmentation.texts[read].clone()];
        let mut word_like = segmentation.is_word_like[read];
        let mut kind = segmentation.kinds[read];
        let mut start = segmentation.starts[read];

        if kind == SegmentBreakKind::Glue {
            let mut glue_parts = vec![text_parts[0].clone()];
            let glue_start = start;
            read += 1;
            while read < segmentation.len && segmentation.kinds[read] == SegmentBreakKind::Glue {
                glue_parts.push(segmentation.texts[read].clone());
                read += 1;
            }
            let glue_text = join_text_parts(&glue_parts);

            if read < segmentation.len && segmentation.kinds[read] == SegmentBreakKind::Text {
                text_parts[0] = glue_text;
                text_parts.push(segmentation.texts[read].clone());
                word_like = segmentation.is_word_like[read];
                kind = SegmentBreakKind::Text;
                start = glue_start;
                read += 1;
            } else {
                texts.push(glue_text);
                is_word_like.push(false);
                kinds.push(SegmentBreakKind::Glue);
                starts.push(glue_start);
                continue;
            }
        } else {
            read += 1;
        }

        if kind == SegmentBreakKind::Text {
            while read < segmentation.len && segmentation.kinds[read] == SegmentBreakKind::Glue {
                let mut glue_parts = Vec::new();
                while read < segmentation.len && segmentation.kinds[read] == SegmentBreakKind::Glue
                {
                    glue_parts.push(segmentation.texts[read].clone());
                    read += 1;
                }
                let glue_text = join_text_parts(&glue_parts);
                if read < segmentation.len && segmentation.kinds[read] == SegmentBreakKind::Text {
                    text_parts.push(glue_text);
                    text_parts.push(segmentation.texts[read].clone());
                    word_like = word_like || segmentation.is_word_like[read];
                    read += 1;
                    continue;
                }
                text_parts.push(glue_text);
            }
        }

        texts.push(join_text_parts(&text_parts));
        is_word_like.push(word_like);
        kinds.push(kind);
        starts.push(start);
    }

    MergedSegmentation {
        len: texts.len(),
        texts,
        is_word_like,
        kinds,
        starts,
    }
}

fn carry_trailing_forward_sticky_across_cjk_boundary(
    segmentation: MergedSegmentation,
) -> MergedSegmentation {
    let mut texts = segmentation.texts.clone();
    let is_word_like = segmentation.is_word_like.clone();
    let kinds = segmentation.kinds.clone();
    let mut starts = segmentation.starts.clone();

    for i in 0..texts.len().saturating_sub(1) {
        if kinds[i] != SegmentBreakKind::Text || kinds[i + 1] != SegmentBreakKind::Text {
            continue;
        }
        if !is_cjk(&texts[i]) || !is_cjk(&texts[i + 1]) {
            continue;
        }

        let Some((head, tail)) = split_trailing_forward_sticky_cluster(&texts[i]) else {
            continue;
        };

        texts[i] = head.clone();
        texts[i + 1] = format!("{tail}{}", texts[i + 1]);
        starts[i + 1] = starts[i] + head.len();
    }

    MergedSegmentation {
        len: texts.len(),
        texts,
        is_word_like,
        kinds,
        starts,
    }
}

fn merge_arabic_no_space_runs(segmentation: MergedSegmentation) -> MergedSegmentation {
    let mut texts = segmentation.texts.clone();
    let mut is_word_like = segmentation.is_word_like.clone();
    let mut kinds = segmentation.kinds.clone();
    let mut starts = segmentation.starts.clone();

    for i in 0..texts.len().saturating_sub(1) {
        if kinds[i] != SegmentBreakKind::Text || kinds[i + 1] != SegmentBreakKind::Text {
            continue;
        }
        if !contains_arabic_script(&texts[i]) || !contains_arabic_script(&texts[i + 1]) {
            continue;
        }
        if !has_arabic_no_space_punctuation(true, last_code_point(&texts[i])) {
            continue;
        }

        let next_text = texts[i + 1].clone();
        texts[i].push_str(&next_text);
        is_word_like[i] = is_word_like[i] || is_word_like[i + 1];
        texts[i + 1].clear();
    }

    let mut compact_len = 0usize;
    for read in 0..texts.len() {
        if texts[read].is_empty() {
            continue;
        }
        if compact_len != read {
            texts[compact_len] = texts[read].clone();
            is_word_like[compact_len] = is_word_like[read];
            kinds[compact_len] = kinds[read];
            starts[compact_len] = starts[read];
        }
        compact_len += 1;
    }

    texts.truncate(compact_len);
    is_word_like.truncate(compact_len);
    kinds.truncate(compact_len);
    starts.truncate(compact_len);

    MergedSegmentation {
        len: compact_len,
        texts,
        is_word_like,
        kinds,
        starts,
    }
}

fn word_segments(text: &str) -> Vec<WordSegment<'_>> {
    let _locale = analysis_locale_lock()
        .read()
        .expect("analysis locale lock poisoned");
    let segmenter = WordSegmenter::new_auto(WordBreakInvariantOptions::default());
    let boundaries: Vec<(usize, WordType)> =
        segmenter.segment_str(text).iter_with_word_type().collect();
    let mut segments = Vec::new();

    for window in boundaries.windows(2) {
        let (start, _) = window[0];
        let (end, word_type) = window[1];
        segments.push(WordSegment {
            segment: &text[start..end],
            is_word_like: word_type.is_word_like(),
            index: start,
        });
    }

    segments
}

fn append_piece_to_previous(
    prev_index: usize,
    piece: &SegmentationPiece,
    piece_contains_cjk: bool,
    piece_contains_arabic_script: bool,
    piece_ends_with_closing_quote: bool,
    piece_ends_with_myanmar_medial_glue: bool,
    piece_last_code_point: Option<char>,
    merged_texts: &mut [String],
    merged_text_parts: &mut [Vec<String>],
    merged_word_like: &mut [bool],
    merged_single_char_run_chars: &mut [Option<char>],
    merged_single_char_run_lengths: &mut [usize],
    merged_contains_cjk: &mut [bool],
    merged_contains_arabic_script: &mut [bool],
    merged_ends_with_closing_quote: &mut [bool],
    merged_ends_with_myanmar_medial_glue: &mut [bool],
    merged_has_arabic_no_space_punctuation: &mut [bool],
) {
    if merged_single_char_run_chars[prev_index].is_some() {
        let materialized = materialize_deferred_single_char_run(
            merged_texts,
            merged_single_char_run_chars,
            merged_single_char_run_lengths,
            prev_index,
        );
        merged_text_parts[prev_index] = vec![materialized];
        merged_single_char_run_chars[prev_index] = None;
    }

    merged_text_parts[prev_index].push(piece.text.clone());
    merged_word_like[prev_index] |= piece.is_word_like;
    merged_contains_cjk[prev_index] |= piece_contains_cjk;
    merged_contains_arabic_script[prev_index] |= piece_contains_arabic_script;
    merged_ends_with_closing_quote[prev_index] = piece_ends_with_closing_quote;
    merged_ends_with_myanmar_medial_glue[prev_index] = piece_ends_with_myanmar_medial_glue;
    merged_has_arabic_no_space_punctuation[prev_index] = has_arabic_no_space_punctuation(
        merged_contains_arabic_script[prev_index],
        piece_last_code_point,
    );
}

fn build_merged_segmentation(
    normalized: &str,
    profile: AnalysisProfile,
    white_space_profile: WhiteSpaceProfile,
) -> MergedSegmentation {
    let mut merged_len = 0;
    let mut merged_texts = Vec::new();
    let mut merged_text_parts: Vec<Vec<String>> = Vec::new();
    let mut merged_word_like = Vec::new();
    let mut merged_kinds = Vec::new();
    let mut merged_starts = Vec::new();
    let mut merged_single_char_run_chars: Vec<Option<char>> = Vec::new();
    let mut merged_single_char_run_lengths: Vec<usize> = Vec::new();
    let mut merged_contains_cjk = Vec::new();
    let mut merged_contains_arabic_script = Vec::new();
    let mut merged_ends_with_closing_quote = Vec::new();
    let mut merged_ends_with_myanmar_medial_glue = Vec::new();
    let mut merged_has_arabic_no_space_punctuation = Vec::new();

    for segment in word_segments(normalized) {
        for piece in split_segment_by_break_kind(
            segment.segment,
            segment.is_word_like,
            segment.index,
            white_space_profile,
        ) {
            let is_text = piece.kind == SegmentBreakKind::Text;
            let repeatable_single_char_run_char =
                get_repeatable_single_char_run_char(&piece.text, piece.is_word_like, piece.kind);
            let piece_contains_cjk = is_cjk(&piece.text);
            let piece_contains_arabic_script = contains_arabic_script(&piece.text);
            let piece_last_code_point = last_code_point(&piece.text);
            let piece_ends_with_closing_quote = ends_with_closing_quote(&piece.text);
            let piece_ends_with_myanmar_medial_glue = ends_with_myanmar_medial_glue(&piece.text);

            if merged_len > 0 {
                let prev_index = merged_len - 1;
                let can_append = if profile.carry_cjk_after_closing_quote
                    && is_text
                    && merged_kinds[prev_index] == SegmentBreakKind::Text
                    && piece_contains_cjk
                    && merged_contains_cjk[prev_index]
                    && merged_ends_with_closing_quote[prev_index]
                {
                    true
                } else if is_text
                    && merged_kinds[prev_index] == SegmentBreakKind::Text
                    && is_cjk_line_start_prohibited_segment(&piece.text)
                    && merged_contains_cjk[prev_index]
                {
                    true
                } else if is_text
                    && merged_kinds[prev_index] == SegmentBreakKind::Text
                    && merged_ends_with_myanmar_medial_glue[prev_index]
                {
                    true
                } else if is_text
                    && merged_kinds[prev_index] == SegmentBreakKind::Text
                    && piece_contains_arabic_script
                    && merged_has_arabic_no_space_punctuation[prev_index]
                {
                    true
                } else if let Some(run_char) = repeatable_single_char_run_char {
                    merged_kinds[prev_index] == SegmentBreakKind::Text
                        && merged_single_char_run_chars[prev_index] == Some(run_char)
                } else {
                    is_text
                        && !piece.is_word_like
                        && merged_kinds[prev_index] == SegmentBreakKind::Text
                        && !merged_contains_cjk[prev_index]
                        && (is_left_sticky_punctuation_segment(&piece.text)
                            || (piece.text == "-" && merged_word_like[prev_index]))
                };

                if can_append {
                    if let Some(run_char) = repeatable_single_char_run_char {
                        if merged_kinds[prev_index] == SegmentBreakKind::Text
                            && merged_single_char_run_chars[prev_index] == Some(run_char)
                        {
                            merged_single_char_run_lengths[prev_index] += 1;
                            continue;
                        }
                    }

                    append_piece_to_previous(
                        prev_index,
                        &piece,
                        piece_contains_cjk,
                        piece_contains_arabic_script,
                        piece_ends_with_closing_quote,
                        piece_ends_with_myanmar_medial_glue,
                        piece_last_code_point,
                        &mut merged_texts,
                        &mut merged_text_parts,
                        &mut merged_word_like,
                        &mut merged_single_char_run_chars,
                        &mut merged_single_char_run_lengths,
                        &mut merged_contains_cjk,
                        &mut merged_contains_arabic_script,
                        &mut merged_ends_with_closing_quote,
                        &mut merged_ends_with_myanmar_medial_glue,
                        &mut merged_has_arabic_no_space_punctuation,
                    );

                    if is_text
                        && merged_kinds[prev_index] == SegmentBreakKind::Text
                        && piece_contains_arabic_script
                        && merged_has_arabic_no_space_punctuation[prev_index]
                    {
                        merged_word_like[prev_index] = true;
                    }
                    continue;
                }
            }

            merged_texts.push(piece.text.clone());
            merged_text_parts.push(vec![piece.text.clone()]);
            merged_word_like.push(piece.is_word_like);
            merged_kinds.push(piece.kind);
            merged_starts.push(piece.start);
            merged_single_char_run_chars.push(repeatable_single_char_run_char);
            merged_single_char_run_lengths
                .push(usize::from(repeatable_single_char_run_char.is_some()));
            merged_contains_cjk.push(piece_contains_cjk);
            merged_contains_arabic_script.push(piece_contains_arabic_script);
            merged_ends_with_closing_quote.push(piece_ends_with_closing_quote);
            merged_ends_with_myanmar_medial_glue.push(piece_ends_with_myanmar_medial_glue);
            merged_has_arabic_no_space_punctuation.push(has_arabic_no_space_punctuation(
                piece_contains_arabic_script,
                piece_last_code_point,
            ));
            merged_len += 1;
        }
    }

    for i in 0..merged_len {
        if merged_single_char_run_chars[i].is_some() {
            merged_texts[i] = materialize_deferred_single_char_run(
                &mut merged_texts,
                &merged_single_char_run_chars,
                &merged_single_char_run_lengths,
                i,
            );
            continue;
        }
        merged_texts[i] = join_text_parts(&merged_text_parts[i]);
    }

    for i in 1..merged_len {
        if merged_kinds[i] == SegmentBreakKind::Text
            && !merged_word_like[i]
            && is_escaped_quote_cluster_segment(&merged_texts[i])
            && merged_kinds[i - 1] == SegmentBreakKind::Text
            && !merged_contains_cjk[i - 1]
        {
            let suffix = merged_texts[i].clone();
            merged_texts[i - 1].push_str(&suffix);
            merged_word_like[i - 1] |= merged_word_like[i];
            merged_texts[i].clear();
        }
    }

    let mut forward_sticky_prefix_parts: Vec<Option<Vec<String>>> = vec![None; merged_len];
    let mut next_live_index: Option<usize> = None;
    for i in (0..merged_len).rev() {
        let text = merged_texts[i].clone();
        if text.is_empty() {
            continue;
        }

        if merged_kinds[i] == SegmentBreakKind::Text
            && !merged_word_like[i]
            && is_forward_sticky_cluster_segment(&text)
        {
            if let Some(next_index) = next_live_index {
                if merged_kinds[next_index] == SegmentBreakKind::Text {
                    let prefix_parts =
                        forward_sticky_prefix_parts[next_index].get_or_insert_with(Vec::new);
                    prefix_parts.push(text);
                    merged_starts[next_index] = merged_starts[i];
                    merged_texts[i].clear();
                    continue;
                }
            }
        }

        next_live_index = Some(i);
    }

    for i in 0..merged_len {
        if let Some(prefix_parts) = &forward_sticky_prefix_parts[i] {
            merged_texts[i] = join_reversed_prefix_parts(prefix_parts, &merged_texts[i]);
        }
    }

    let compact_len = compact_segmentation_parts(
        &mut merged_texts,
        &mut merged_word_like,
        &mut merged_kinds,
        &mut merged_starts,
    );

    let mut merged = merge_glue_connected_text_runs(MergedSegmentation {
        len: compact_len,
        texts: merged_texts,
        is_word_like: merged_word_like,
        kinds: merged_kinds,
        starts: merged_starts,
    });

    merged = merge_url_like_runs(merged);
    merged = merge_url_query_runs(merged);
    merged = merge_numeric_runs(merged);
    merged = split_hyphenated_numeric_runs(merged);
    merged = merge_ascii_punctuation_chains(merged);
    merged = carry_trailing_forward_sticky_across_cjk_boundary(merged);
    merged = merge_arabic_no_space_runs(merged);

    for i in 0..merged.len.saturating_sub(1) {
        let Some((space, marks)) = split_leading_space_and_marks(&merged.texts[i]) else {
            continue;
        };
        if !matches!(
            merged.kinds[i],
            SegmentBreakKind::Space | SegmentBreakKind::PreservedSpace
        ) || merged.kinds[i + 1] != SegmentBreakKind::Text
            || !contains_arabic_script(&merged.texts[i + 1])
        {
            continue;
        }

        merged.texts[i] = space.clone();
        merged.is_word_like[i] = false;
        merged.kinds[i] = if merged.kinds[i] == SegmentBreakKind::PreservedSpace {
            SegmentBreakKind::PreservedSpace
        } else {
            SegmentBreakKind::Space
        };
        merged.texts[i + 1] = format!("{marks}{}", merged.texts[i + 1]);
        merged.starts[i + 1] = merged.starts[i] + space.len();
    }

    merged
}

fn compile_analysis_chunks(
    segmentation: &MergedSegmentation,
    white_space_profile: WhiteSpaceProfile,
) -> Vec<AnalysisChunk> {
    if segmentation.len == 0 {
        return Vec::new();
    }

    if !white_space_profile.preserve_hard_breaks {
        return vec![AnalysisChunk {
            start_segment_index: 0,
            end_segment_index: segmentation.len,
            consumed_end_segment_index: segmentation.len,
        }];
    }

    let mut chunks = Vec::new();
    let mut start_segment_index = 0;
    for i in 0..segmentation.len {
        if segmentation.kinds[i] != SegmentBreakKind::HardBreak {
            continue;
        }

        chunks.push(AnalysisChunk {
            start_segment_index,
            end_segment_index: i,
            consumed_end_segment_index: i + 1,
        });
        start_segment_index = i + 1;
    }

    if start_segment_index < segmentation.len {
        chunks.push(AnalysisChunk {
            start_segment_index,
            end_segment_index: segmentation.len,
            consumed_end_segment_index: segmentation.len,
        });
    }

    chunks
}

fn merge_keep_all_text_segments(segmentation: MergedSegmentation) -> MergedSegmentation {
    if segmentation.len <= 1 {
        return segmentation;
    }

    let mut texts = Vec::new();
    let mut is_word_like = Vec::new();
    let mut kinds = Vec::new();
    let mut starts = Vec::new();

    let mut pending_text_parts: Option<Vec<String>> = None;
    let mut pending_word_like = false;
    let mut pending_start = 0;
    let mut pending_contains_cjk = false;
    let mut pending_can_continue = false;

    let flush_pending_text = |texts: &mut Vec<String>,
                              is_word_like: &mut Vec<bool>,
                              kinds: &mut Vec<SegmentBreakKind>,
                              starts: &mut Vec<usize>,
                              pending_text_parts: &mut Option<Vec<String>>,
                              pending_word_like: &mut bool,
                              pending_start: usize| {
        if let Some(parts) = pending_text_parts.take() {
            texts.push(join_text_parts(&parts));
            is_word_like.push(*pending_word_like);
            kinds.push(SegmentBreakKind::Text);
            starts.push(pending_start);
        }
    };

    for i in 0..segmentation.len {
        let text = &segmentation.texts[i];
        let kind = segmentation.kinds[i];
        let word_like = segmentation.is_word_like[i];
        let start = segmentation.starts[i];

        if kind == SegmentBreakKind::Text {
            let text_contains_cjk = contains_cjk_text(text);
            let text_can_continue = can_continue_keep_all_text_run(text);

            if pending_text_parts.is_some() && pending_contains_cjk && pending_can_continue {
                pending_text_parts
                    .as_mut()
                    .expect("pending text")
                    .push(text.clone());
                pending_word_like |= word_like;
                pending_contains_cjk |= text_contains_cjk;
                pending_can_continue = text_can_continue;
                continue;
            }

            flush_pending_text(
                &mut texts,
                &mut is_word_like,
                &mut kinds,
                &mut starts,
                &mut pending_text_parts,
                &mut pending_word_like,
                pending_start,
            );
            pending_text_parts = Some(vec![text.clone()]);
            pending_word_like = word_like;
            pending_start = start;
            pending_contains_cjk = text_contains_cjk;
            pending_can_continue = text_can_continue;
            continue;
        }

        flush_pending_text(
            &mut texts,
            &mut is_word_like,
            &mut kinds,
            &mut starts,
            &mut pending_text_parts,
            &mut pending_word_like,
            pending_start,
        );
        texts.push(text.clone());
        is_word_like.push(word_like);
        kinds.push(kind);
        starts.push(start);
    }

    flush_pending_text(
        &mut texts,
        &mut is_word_like,
        &mut kinds,
        &mut starts,
        &mut pending_text_parts,
        &mut pending_word_like,
        pending_start,
    );

    MergedSegmentation {
        len: texts.len(),
        texts,
        is_word_like,
        kinds,
        starts,
    }
}

pub fn analyze_text(
    text: &str,
    profile: AnalysisProfile,
    white_space: Option<WhiteSpaceMode>,
    word_break: Option<WordBreakMode>,
) -> TextAnalysis {
    let white_space_profile = get_white_space_profile(white_space);
    let normalized = match white_space_profile.mode {
        WhiteSpaceMode::PreWrap => normalize_whitespace_pre_wrap(text),
        WhiteSpaceMode::Normal => normalize_whitespace_normal(text),
    };

    if normalized.is_empty() {
        return TextAnalysis {
            normalized,
            chunks: Vec::new(),
            len: 0,
            texts: Vec::new(),
            is_word_like: Vec::new(),
            kinds: Vec::new(),
            starts: Vec::new(),
        };
    }

    let word_break_mode = word_break.unwrap_or(WordBreakMode::Normal);
    let segmentation = build_merged_segmentation(&normalized, profile, white_space_profile);
    let segmentation = if word_break_mode == WordBreakMode::KeepAll {
        merge_keep_all_text_segments(segmentation)
    } else {
        segmentation
    };

    TextAnalysis {
        normalized,
        chunks: compile_analysis_chunks(&segmentation, white_space_profile),
        len: segmentation.len,
        texts: segmentation.texts,
        is_word_like: segmentation.is_word_like,
        kinds: segmentation.kinds,
        starts: segmentation.starts,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        AnalysisProfile, SegmentBreakKind, WhiteSpaceMode, WordBreakMode, analyze_text,
        can_continue_keep_all_text_run, is_cjk, normalize_whitespace_normal,
    };

    #[test]
    fn normal_whitespace_collapses_and_trims() {
        assert_eq!(
            normalize_whitespace_normal("  Hello\t \n  World  "),
            "Hello World"
        );
    }

    #[test]
    fn pre_wrap_keeps_hard_breaks() {
        let analysis = analyze_text(
            "Hello\nWorld",
            AnalysisProfile {
                carry_cjk_after_closing_quote: false,
            },
            Some(WhiteSpaceMode::PreWrap),
            None,
        );
        assert_eq!(
            analysis.kinds,
            vec![
                SegmentBreakKind::Text,
                SegmentBreakKind::HardBreak,
                SegmentBreakKind::Text
            ]
        );
    }

    #[test]
    fn keep_all_merges_cjk_runs() {
        let analysis = analyze_text(
            "你好世界",
            AnalysisProfile {
                carry_cjk_after_closing_quote: false,
            },
            None,
            Some(WordBreakMode::KeepAll),
        );
        assert_eq!(analysis.len, 1);
    }

    #[test]
    fn keep_all_glue_guard_matches_cjk_punctuation() {
        assert!(!can_continue_keep_all_text_run("你好，"));
        assert!(can_continue_keep_all_text_run("你好"));
    }

    #[test]
    fn cjk_detection_covers_hangul_compatibility_jamo_and_extension_blocks() {
        assert!(is_cjk("ㅋ"));
        assert!(is_cjk("\u{2EBF0}"));
        assert!(is_cjk("\u{31350}"));
        assert!(is_cjk("\u{323B0}"));
        assert!(!is_cjk("hello"));
    }

    #[test]
    fn keeps_closing_punctuation_attached_to_preceding_word() {
        let analysis = analyze_text(
            "hello.",
            AnalysisProfile {
                carry_cjk_after_closing_quote: false,
            },
            None,
            None,
        );
        assert_eq!(analysis.texts, vec!["hello."]);
    }

    #[test]
    fn keeps_arabic_punctuation_attached_to_preceding_word() {
        let analysis = analyze_text(
            "مرحبا، عالم؟",
            AnalysisProfile {
                carry_cjk_after_closing_quote: false,
            },
            None,
            None,
        );
        assert_eq!(analysis.texts, vec!["مرحبا،", " ", "عالم؟"]);
    }

    #[test]
    fn keeps_arabic_no_space_punctuation_clusters_together() {
        let analysis = analyze_text(
            "فيقول:وعليك السلام",
            AnalysisProfile {
                carry_cjk_after_closing_quote: false,
            },
            None,
            None,
        );
        assert_eq!(analysis.texts, vec!["فيقول:وعليك", " ", "السلام"]);
    }

    #[test]
    fn keeps_opening_and_closing_quotes_glued_by_context() {
        let analysis = analyze_text(
            "said \"hello\" there",
            AnalysisProfile {
                carry_cjk_after_closing_quote: false,
            },
            None,
            None,
        );
        assert_eq!(analysis.texts, vec!["said", " ", "\"hello\"", " ", "there"]);
    }

    #[test]
    fn keeps_url_like_runs_together() {
        let analysis = analyze_text(
            "see https://example.com/reports/q3?lang=ar&mode=full now",
            AnalysisProfile {
                carry_cjk_after_closing_quote: false,
            },
            None,
            None,
        );
        assert_eq!(
            analysis.texts,
            vec![
                "see",
                " ",
                "https://example.com/reports/q3?",
                "lang=ar&mode=full",
                " ",
                "now",
            ]
        );
    }

    #[test]
    fn keeps_no_space_ascii_punctuation_chains_together() {
        let analysis = analyze_text(
            "foo;bar foo:bar foo,bar as;lkdfjals;k",
            AnalysisProfile {
                carry_cjk_after_closing_quote: false,
            },
            None,
            None,
        );
        assert_eq!(
            analysis.texts,
            vec![
                "foo;bar",
                " ",
                "foo:bar",
                " ",
                "foo,bar",
                " ",
                "as;lkdfjals;k",
            ]
        );
    }

    #[test]
    fn keeps_numeric_time_ranges_together() {
        let analysis = analyze_text(
            "window 7:00-9:00 only",
            AnalysisProfile {
                carry_cjk_after_closing_quote: false,
            },
            None,
            None,
        );
        assert_eq!(
            analysis.texts,
            vec!["window", " ", "7:00-", "9:00", " ", "only"]
        );
    }

    #[test]
    fn splits_hyphenated_numeric_identifiers() {
        let analysis = analyze_text(
            "SSN 420-69-8008 filed",
            AnalysisProfile {
                carry_cjk_after_closing_quote: false,
            },
            None,
            None,
        );
        assert_eq!(
            analysis.texts,
            vec!["SSN", " ", "420-", "69-", "8008", " ", "filed"]
        );
    }

    #[test]
    fn keeps_em_dash_breakable() {
        let analysis = analyze_text(
            "universe—so",
            AnalysisProfile {
                carry_cjk_after_closing_quote: false,
            },
            None,
            None,
        );
        assert_eq!(analysis.texts, vec!["universe", "—", "so"]);
    }

    #[test]
    fn coalesces_repeated_punctuation_runs() {
        let analysis = analyze_text(
            "=== heading ===",
            AnalysisProfile {
                carry_cjk_after_closing_quote: false,
            },
            None,
            None,
        );
        assert_eq!(analysis.texts, vec!["===", " ", "heading", " ", "==="]);
    }
}
