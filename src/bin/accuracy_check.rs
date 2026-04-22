use pretext_rs::{layout_with_lines, prepare_with_segments, test_data::TEXTS};

fn main() {
    let font = "16px Test Sans";
    let widths = [150.0, 250.0, 400.0];
    let mut sample_count = 0usize;
    let mut line_count_total = 0usize;
    let mut max_height = 0.0_f64;

    for sample in TEXTS {
        for width in widths {
            let prepared = prepare_with_segments(sample.text, font, None);
            let result = layout_with_lines(&prepared, width, 20.0);
            sample_count += 1;
            line_count_total += result.line_count;
            max_height = max_height.max(result.height);

            println!(
                "{} | width={} | lines={} | height={}",
                sample.label, width, result.line_count, result.height
            );
        }
    }

    println!("checked_samples={sample_count}");
    println!("line_count_total={line_count_total}");
    println!("max_height={max_height}");
}
