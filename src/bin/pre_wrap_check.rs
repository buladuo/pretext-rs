use pretext_rs::{PrepareOptions, WhiteSpaceMode, layout_with_lines, prepare_with_segments};

struct OracleCase {
    label: &'static str,
    text: &'static str,
    width: f64,
    expected: &'static [&'static str],
}

const CASES: &[OracleCase] = &[
    OracleCase {
        label: "hard break",
        text: "a\nb",
        width: 220.0,
        expected: &["a", "b"],
    },
    OracleCase {
        label: "double hard break",
        text: "\n\n",
        width: 220.0,
        expected: &["", ""],
    },
    OracleCase {
        label: "trailing final break",
        text: "a\n",
        width: 220.0,
        expected: &["a"],
    },
    OracleCase {
        label: "whitespace-only middle line",
        text: "foo\n  \nbar",
        width: 220.0,
        expected: &["foo", "  ", "bar"],
    },
    OracleCase {
        label: "spaces before hard break",
        text: "foo  \nbar",
        width: 220.0,
        expected: &["foo  ", "bar"],
    },
    OracleCase {
        label: "tab before hard break",
        text: "foo\t\nbar",
        width: 220.0,
        expected: &["foo\t", "bar"],
    },
];

fn main() {
    let mut ok = true;

    for case in CASES {
        let prepared = prepare_with_segments(
            case.text,
            "18px Test Sans",
            Some(PrepareOptions {
                white_space: Some(WhiteSpaceMode::PreWrap),
                word_break: None,
            }),
        );
        let lines = layout_with_lines(&prepared, case.width, 32.0)
            .lines
            .into_iter()
            .map(|line| line.text)
            .collect::<Vec<_>>();

        if lines.iter().map(String::as_str).collect::<Vec<_>>() == case.expected {
            println!("ok   {}", case.label);
        } else {
            ok = false;
            println!(
                "fail {} expected={:?} actual={:?}",
                case.label, case.expected, lines
            );
        }
    }

    if !ok {
        std::process::exit(1);
    }
}
