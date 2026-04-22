use std::time::Instant;

use pretext_rs::{layout, prepare, test_data::TEXTS};

fn main() {
    let font = "16px Test Sans";
    let line_height = 20.0;
    let widths = [150.0, 220.0, 320.0, 480.0];

    let prepare_start = Instant::now();
    let prepared = TEXTS
        .iter()
        .map(|sample| prepare(sample.text, font, None))
        .collect::<Vec<_>>();
    let prepare_elapsed = prepare_start.elapsed();

    let layout_iterations = 5_000usize;
    let layout_start = Instant::now();
    let mut total_line_count = 0usize;
    for _ in 0..layout_iterations {
        for prepared_text in &prepared {
            for width in widths {
                total_line_count += layout(prepared_text, width, line_height).line_count;
            }
        }
    }
    let layout_elapsed = layout_start.elapsed();

    println!("samples={}", prepared.len());
    println!("prepare_ms={:.3}", prepare_elapsed.as_secs_f64() * 1_000.0);
    println!("layout_ms={:.3}", layout_elapsed.as_secs_f64() * 1_000.0);
    println!("layout_iterations={layout_iterations}");
    println!("total_line_count={total_line_count}");
}
