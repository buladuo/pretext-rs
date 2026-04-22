use std::{fs, path::PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
struct CorpusSweepRow {
    width: i64,
    #[serde(rename = "contentWidth")]
    _content_width: Option<f64>,
    #[serde(rename = "predictedHeight")]
    predicted_height: f64,
    #[serde(rename = "actualHeight")]
    actual_height: f64,
    #[serde(rename = "diffPx")]
    diff_px: f64,
    #[serde(rename = "predictedLineCount")]
    predicted_line_count: Option<usize>,
    #[serde(rename = "browserLineCount")]
    browser_line_count: Option<usize>,
}

#[derive(Debug, Deserialize)]
struct CorpusSweepReport {
    status: String,
    #[serde(rename = "corpusId")]
    corpus_id: Option<String>,
    title: Option<String>,
    language: Option<String>,
    rows: Option<Vec<CorpusSweepRow>>,
    message: Option<String>,
}

#[derive(Debug, Serialize)]
struct SweepMismatch {
    width: i64,
    #[serde(rename = "diffPx")]
    diff_px: i64,
    #[serde(rename = "predictedHeight")]
    predicted_height: i64,
    #[serde(rename = "actualHeight")]
    actual_height: i64,
    #[serde(rename = "predictedLineCount")]
    predicted_line_count: Option<usize>,
    #[serde(rename = "browserLineCount")]
    browser_line_count: Option<usize>,
}

#[derive(Debug, Serialize)]
struct SweepSummary {
    #[serde(rename = "corpusId")]
    corpus_id: String,
    language: String,
    title: String,
    browser: String,
    start: i64,
    end: i64,
    step: i64,
    #[serde(rename = "widthCount")]
    width_count: usize,
    #[serde(rename = "exactCount")]
    exact_count: usize,
    mismatches: Vec<SweepMismatch>,
}

fn parse_arg(name: &str, default: Option<&str>) -> String {
    std::env::args()
        .find_map(|arg| {
            arg.strip_prefix(&format!("--{name}="))
                .map(ToOwned::to_owned)
        })
        .or_else(|| default.map(ToOwned::to_owned))
        .unwrap_or_else(|| panic!("missing --{name}"))
}

fn main() {
    let input = PathBuf::from(parse_arg("input", Some("corpus-sweep-report.json")));
    let browser = parse_arg("browser", Some("chrome"));
    let start = parse_arg("start", Some("300"))
        .parse::<i64>()
        .expect("start");
    let end = parse_arg("end", Some("900")).parse::<i64>().expect("end");
    let step = parse_arg("step", Some("10")).parse::<i64>().expect("step");
    let output = std::env::args().find_map(|arg| arg.strip_prefix("--output=").map(PathBuf::from));

    let raw = fs::read_to_string(&input)
        .unwrap_or_else(|error| panic!("read {}: {error}", input.display()));
    let report: CorpusSweepReport = serde_json::from_str(&raw)
        .unwrap_or_else(|error| panic!("parse {}: {error}", input.display()));

    if report.status == "error" {
        panic!(
            "corpus sweep report error: {}",
            report.message.unwrap_or_else(|| "unknown error".into())
        );
    }

    let rows = report.rows.unwrap_or_default();
    let mismatches = rows
        .iter()
        .filter(|row| row.diff_px.round() as i64 != 0)
        .map(|row| SweepMismatch {
            width: row.width,
            diff_px: row.diff_px.round() as i64,
            predicted_height: row.predicted_height.round() as i64,
            actual_height: row.actual_height.round() as i64,
            predicted_line_count: row.predicted_line_count,
            browser_line_count: row.browser_line_count,
        })
        .collect::<Vec<_>>();

    let summary = SweepSummary {
        corpus_id: report.corpus_id.unwrap_or_else(|| "unknown".into()),
        language: report.language.unwrap_or_default(),
        title: report.title.unwrap_or_default(),
        browser,
        start,
        end,
        step,
        width_count: rows.len(),
        exact_count: rows.len().saturating_sub(mismatches.len()),
        mismatches,
    };

    let json = serde_json::to_string_pretty(&summary).expect("serialize summary");
    if let Some(output) = output {
        fs::write(&output, format!("{json}\n"))
            .unwrap_or_else(|error| panic!("write {}: {error}", output.display()));
        println!("wrote {}", output.display());
    } else {
        println!("{json}");
    }
}

#[cfg(test)]
mod tests {
    use super::CorpusSweepReport;

    #[test]
    fn parses_sweep_report() {
        let json = r#"{"status":"ready","rows":[{"width":300,"predictedHeight":20,"actualHeight":20,"diffPx":0,"predictedLineCount":1,"browserLineCount":1}]}"#;
        let report: CorpusSweepReport = serde_json::from_str(json).expect("parse");
        assert_eq!(report.status, "ready");
        assert_eq!(report.rows.expect("rows").len(), 1);
    }
}
