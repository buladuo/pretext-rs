use std::sync::Arc;

use pretext_rs::{HeuristicTextMeasurer, TextMeasurer, layout, prepare, set_text_measurer};

#[derive(Debug)]
struct MonospaceMeasurer;

impl TextMeasurer for MonospaceMeasurer {
    fn measure_text(&self, text: &str, _font: &str) -> f64 {
        text.chars().count() as f64 * 10.0
    }
}

fn main() {
    set_text_measurer(Arc::new(MonospaceMeasurer));

    let prepared = prepare("monospace width demo", "16px Test Sans", None);
    let result = layout(&prepared, 80.0, 20.0);
    println!("custom line_count={}", result.line_count);
    println!("custom height={}", result.height);

    set_text_measurer(Arc::new(HeuristicTextMeasurer));
}
