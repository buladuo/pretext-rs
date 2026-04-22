use pretext_rs::{
    LayoutCursor, layout_next_line_range, materialize_line_range, measure_line_stats,
    prepare_with_segments,
};

fn main() {
    let prepared = prepare_with_segments(
        "foo trans\u{00AD}atlantic said \"hello\" to 世界 and waved.",
        "16px Test Sans",
        None,
    );

    let stats = measure_line_stats(&prepared, 90.0);
    println!("line_count={}", stats.line_count);
    println!("max_line_width={}", stats.max_line_width);

    let mut cursor = LayoutCursor::default();
    let mut line_index = 0usize;
    while let Some(range) = layout_next_line_range(&prepared, &cursor, 90.0) {
        let line = materialize_line_range(&prepared, &range);
        println!("{line_index}: {:?} width={}", line.text, line.width);
        cursor = line.end;
        line_index += 1;
    }
}
