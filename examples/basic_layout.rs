use pretext_rs::{PrepareOptions, WhiteSpaceMode, layout, prepare};

fn main() {
    let prepared = prepare(
        "AGI 春天到了. بدأت الرحلة 🚀",
        "16px Test Sans",
        Some(PrepareOptions {
            white_space: Some(WhiteSpaceMode::Normal),
            word_break: None,
        }),
    );

    let result = layout(&prepared, 180.0, 22.0);
    println!("line_count={}", result.line_count);
    println!("height={}", result.height);
}
