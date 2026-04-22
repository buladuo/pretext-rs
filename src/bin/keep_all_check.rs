use pretext_rs::{PrepareOptions, WordBreakMode, layout_with_lines, prepare_with_segments};

struct KeepAllCase {
    label: &'static str,
    text: &'static str,
    width: f64,
    expected_first_line: &'static str,
}

const CASES: &[KeepAllCase] = &[
    KeepAllCase {
        label: "latin plus cjk",
        text: "A 中文测试",
        width: 32.1,
        expected_first_line: "A ",
    },
    KeepAllCase {
        label: "mixed no-space cjk run",
        text: "日本語foo-bar",
        width: 58.1,
        expected_first_line: "日本語f",
    },
    KeepAllCase {
        label: "glue before cjk",
        text: "foo\u{00A0}世界",
        width: 120.0,
        expected_first_line: "foo\u{00A0}世界",
    },
];

fn main() {
    let mut ok = true;

    for case in CASES {
        let prepared = prepare_with_segments(
            case.text,
            "16px Test Sans",
            Some(PrepareOptions {
                white_space: None,
                word_break: Some(WordBreakMode::KeepAll),
            }),
        );
        let lines = layout_with_lines(&prepared, case.width, 19.0);
        let first_line = lines
            .lines
            .first()
            .map(|line| line.text.as_str())
            .unwrap_or("");

        if first_line == case.expected_first_line {
            println!("ok   {}", case.label);
        } else {
            ok = false;
            println!(
                "fail {} expected_first_line={:?} actual_first_line={:?}",
                case.label, case.expected_first_line, first_line
            );
        }
    }

    if !ok {
        std::process::exit(1);
    }
}
