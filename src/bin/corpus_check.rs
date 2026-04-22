use std::{fs, path::PathBuf};

use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct CorpusReport {
    status: String,
    #[serde(rename = "corpusId")]
    corpus_id: Option<String>,
    title: Option<String>,
    width: Option<f64>,
    #[serde(rename = "predictedHeight")]
    predicted_height: Option<f64>,
    #[serde(rename = "actualHeight")]
    actual_height: Option<f64>,
    #[serde(rename = "diffPx")]
    diff_px: Option<f64>,
    #[serde(rename = "predictedLineCount")]
    predicted_line_count: Option<usize>,
    #[serde(rename = "browserLineCount")]
    browser_line_count: Option<usize>,
    #[serde(rename = "browserLineMethod")]
    browser_line_method: Option<String>,
    #[serde(rename = "extractorSensitivity")]
    extractor_sensitivity: Option<String>,
    #[serde(rename = "maxLineWidthDrift")]
    max_line_width_drift: Option<f64>,
    message: Option<String>,
}

fn parse_input_arg() -> PathBuf {
    let path = std::env::args()
        .find_map(|arg| arg.strip_prefix("--input=").map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("corpus-report.json"));
    path
}

fn main() {
    let input = parse_input_arg();
    let raw = fs::read_to_string(&input)
        .unwrap_or_else(|error| panic!("read {}: {error}", input.display()));
    let report: CorpusReport = serde_json::from_str(&raw)
        .unwrap_or_else(|error| panic!("parse {}: {error}", input.display()));

    if report.status == "error" {
        println!(
            "error: {}",
            report
                .message
                .unwrap_or_else(|| "unknown error".to_string())
        );
        std::process::exit(1);
    }

    println!(
        "{} — {}",
        report.corpus_id.unwrap_or_else(|| "<unknown-id>".into()),
        report.title.unwrap_or_else(|| "<untitled>".into())
    );
    println!(
        "width {} | diff {}px | height {}/{} | lines {}/{}",
        report.width.unwrap_or(0.0),
        report.diff_px.unwrap_or(0.0),
        report.predicted_height.unwrap_or(0.0),
        report.actual_height.unwrap_or(0.0),
        report.predicted_line_count.unwrap_or(0),
        report.browser_line_count.unwrap_or(0),
    );
    if let Some(method) = report.browser_line_method {
        println!("browser method: {method}");
    }
    if let Some(sensitivity) = report.extractor_sensitivity {
        println!("extractor sensitivity: {sensitivity}");
    }
    if let Some(drift) = report.max_line_width_drift {
        println!("max line width drift: {drift:.3}px");
    }
}

#[cfg(test)]
mod tests {
    use super::CorpusReport;

    #[test]
    fn corpus_report_parses_minimal_ready_report() {
        let json = r#"{"status":"ready","corpusId":"demo","title":"Demo","width":320}"#;
        let report: CorpusReport = serde_json::from_str(json).expect("parse report");
        assert_eq!(report.status, "ready");
        assert_eq!(report.corpus_id.as_deref(), Some("demo"));
    }
}
