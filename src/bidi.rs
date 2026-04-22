use unicode_bidi::BidiInfo;

pub fn compute_segment_levels(normalized: &str, seg_starts: &[usize]) -> Option<Vec<i8>> {
    if normalized.is_empty() || seg_starts.is_empty() {
        return None;
    }

    let bidi_info = BidiInfo::new(normalized, None);
    if !bidi_info.has_rtl() {
        return None;
    }

    let mut seg_levels = Vec::with_capacity(seg_starts.len());
    for &start in seg_starts {
        let level = bidi_info.levels.get(start)?.number() as i8;
        seg_levels.push(level);
    }
    Some(seg_levels)
}

#[cfg(test)]
mod tests {
    use super::compute_segment_levels;

    #[test]
    fn ltr_text_skips_levels() {
        assert_eq!(compute_segment_levels("hello world", &[0, 6]), None);
    }

    #[test]
    fn mixed_direction_text_returns_levels() {
        let levels = compute_segment_levels("one اثنان three", &[0, 4, 15]).expect("bidi levels");
        assert_eq!(levels.len(), 3);
        assert_eq!(levels[0], 0);
        assert_eq!(levels[1], 1);
    }
}
