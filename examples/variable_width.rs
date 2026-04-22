use pretext_rs::{LayoutCursor, layout_next_line, prepare_with_segments};

fn main() {
    let prepared = prepare_with_segments(
        "foo trans\u{00AD}atlantic said \"hello\" to 世界 and waved. According to محمد الأحمد, alpha\u{200B}beta 🚀",
        "16px Test Sans",
        None,
    );

    let widths = [140.0, 72.0, 108.0, 64.0, 160.0, 84.0, 116.0, 70.0];
    let mut cursor = LayoutCursor::default();

    for (index, width) in widths.iter().enumerate() {
        let Some(line) = layout_next_line(&prepared, &cursor, *width) else {
            break;
        };
        println!("{index}: width_limit={width} text={:?}", line.text);
        cursor = line.end;
    }
}
