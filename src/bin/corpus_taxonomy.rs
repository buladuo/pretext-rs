use std::{collections::BTreeMap, fs, path::PathBuf};

use regex::Regex;
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
struct CorpusBreakMismatch {
    #[serde(rename = "deltaText")]
    delta_text: String,
    #[serde(rename = "reasonGuess")]
    reason_guess: String,
}

#[derive(Clone, Debug, Deserialize)]
struct CorpusSweepRow {
    width: i64,
    #[serde(rename = "diffPx")]
    diff_px: f64,
    #[serde(rename = "browserLineMethod")]
    browser_line_method: Option<String>,
    #[serde(rename = "maxLineWidthDrift")]
    max_line_width_drift: Option<f64>,
    #[serde(rename = "firstBreakMismatch")]
    first_break_mismatch: Option<CorpusBreakMismatch>,
}

#[derive(Clone, Debug, Deserialize)]
struct CorpusSweepReport {
    status: String,
    rows: Option<Vec<CorpusSweepRow>>,
    message: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum TaxonomyCategory {
    EdgeFit,
    ShapingContext,
    GluePolicy,
    BoundaryDiscovery,
    DiagnosticSensitivity,
    Unknown,
}

impl TaxonomyCategory {
    fn as_str(self) -> &'static str {
        match self {
            TaxonomyCategory::EdgeFit => "edge-fit",
            TaxonomyCategory::ShapingContext => "shaping-context",
            TaxonomyCategory::GluePolicy => "glue-policy",
            TaxonomyCategory::BoundaryDiscovery => "boundary-discovery",
            TaxonomyCategory::DiagnosticSensitivity => "diagnostic-sensitivity",
            TaxonomyCategory::Unknown => "unknown",
        }
    }
}

#[derive(Clone, Debug)]
struct TaxonomyEntry {
    width: i64,
    diff_px: i64,
    category: TaxonomyCategory,
    reason: String,
    delta_text: String,
}

fn classify_taxonomy(row: &CorpusSweepRow) -> TaxonomyCategory {
    let mismatch = row.first_break_mismatch.as_ref();
    let reason = mismatch
        .map(|value| value.reason_guess.as_str())
        .unwrap_or("");
    let quote_or_punctuation_re =
        Regex::new(r#"["'“”‘’«»‹›「」『』（）()［］【】。，、！？!?,.;:—-]"#).expect("valid regex");

    if reason.contains("only") && reason.contains("overflow") {
        return TaxonomyCategory::EdgeFit;
    }
    if reason.contains("segment sum drifts") {
        return TaxonomyCategory::ShapingContext;
    }
    if row.browser_line_method.as_deref() == Some("span-probe")
        && row.max_line_width_drift.unwrap_or(0.0) == 0.0
        && mismatch.is_none()
    {
        return TaxonomyCategory::DiagnosticSensitivity;
    }
    if let Some(mismatch) = mismatch {
        if quote_or_punctuation_re.is_match(&mismatch.delta_text) {
            return TaxonomyCategory::GluePolicy;
        }
        return TaxonomyCategory::BoundaryDiscovery;
    }
    TaxonomyCategory::Unknown
}

fn parse_input_arg() -> PathBuf {
    std::env::args()
        .find_map(|arg| arg.strip_prefix("--input=").map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("corpus-taxonomy-report.json"))
}

fn main() {
    let input = parse_input_arg();
    let raw = fs::read_to_string(&input)
        .unwrap_or_else(|error| panic!("read {}: {error}", input.display()));
    let report: CorpusSweepReport = serde_json::from_str(&raw)
        .unwrap_or_else(|error| panic!("parse {}: {error}", input.display()));

    if report.status == "error" {
        panic!(
            "taxonomy report error: {}",
            report.message.unwrap_or_else(|| "unknown error".into())
        );
    }

    let mut entries = Vec::new();
    for row in report.rows.unwrap_or_default() {
        let diff_px = row.diff_px.round() as i64;
        if diff_px == 0 {
            continue;
        }
        entries.push(TaxonomyEntry {
            width: row.width,
            diff_px,
            category: classify_taxonomy(&row),
            reason: row
                .first_break_mismatch
                .as_ref()
                .map(|value| value.reason_guess.clone())
                .unwrap_or_else(|| "no break diagnostic".into()),
            delta_text: row
                .first_break_mismatch
                .as_ref()
                .map(|value| value.delta_text.clone())
                .unwrap_or_default(),
        });
    }

    if entries.is_empty() {
        println!("all checked widths exact");
        return;
    }

    let mut grouped: BTreeMap<TaxonomyCategory, Vec<TaxonomyEntry>> = BTreeMap::new();
    for entry in entries {
        grouped.entry(entry.category).or_default().push(entry);
    }

    for (category, entries) in grouped {
        println!("{}: {}", category.as_str(), entries.len());
        for entry in entries.iter().take(8) {
            println!(
                "  {}px -> {}{}px | {}{}",
                entry.width,
                if entry.diff_px > 0 { "+" } else { "" },
                entry.diff_px,
                entry.reason,
                if entry.delta_text.is_empty() {
                    String::new()
                } else {
                    format!(" | delta {:?}", entry.delta_text)
                }
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{CorpusBreakMismatch, CorpusSweepRow, TaxonomyCategory, classify_taxonomy};

    #[test]
    fn classifies_edge_fit() {
        let row = CorpusSweepRow {
            width: 400,
            diff_px: 32.0,
            browser_line_method: None,
            max_line_width_drift: None,
            first_break_mismatch: Some(CorpusBreakMismatch {
                delta_text: "".into(),
                reason_guess: "only one line overflows".into(),
            }),
        };
        assert_eq!(classify_taxonomy(&row), TaxonomyCategory::EdgeFit);
    }
}
