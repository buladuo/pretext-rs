use pretext_rs::{
    RichInlineBreak, RichInlineItem, layout_next_rich_inline_line_range,
    materialize_rich_inline_line_range, prepare_rich_inline,
};

fn main() {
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

    let mut cursor = None;
    let mut line_index = 0usize;

    while let Some(range) = layout_next_rich_inline_line_range(&prepared, 120.0, cursor) {
        let line = materialize_rich_inline_line_range(&prepared, &range);
        println!("line {line_index}: width={}", line.width);
        for fragment in line.fragments {
            println!(
                "  item={} text={:?} gap_before={} occupied_width={}",
                fragment.item_index, fragment.text, fragment.gap_before, fragment.occupied_width
            );
        }
        cursor = Some(line.end);
        line_index += 1;
    }
}
