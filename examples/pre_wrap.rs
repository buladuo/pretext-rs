use pretext_rs::{PrepareOptions, WhiteSpaceMode, layout_with_lines, prepare_with_segments};

fn main() {
    let prepared = prepare_with_segments(
        "foo\n  bar baz\n\tquux",
        "16px Test Sans",
        Some(PrepareOptions {
            white_space: Some(WhiteSpaceMode::PreWrap),
            word_break: None,
        }),
    );

    let result = layout_with_lines(&prepared, 62.0, 19.0);
    for (index, line) in result.lines.iter().enumerate() {
        println!("{index}: {:?} width={}", line.text, line.width);
    }
}
