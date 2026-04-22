use std::{collections::BTreeMap, fs, path::PathBuf};

use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
struct VariantMismatch {
    width: i64,
    #[serde(rename = "diffPx")]
    diff_px: i64,
    #[serde(rename = "predictedHeight")]
    _predicted_height: Option<i64>,
    #[serde(rename = "actualHeight")]
    _actual_height: Option<i64>,
}

#[derive(Clone, Debug, Deserialize)]
struct VariantResult {
    _id: String,
    label: String,
    _font: String,
    #[serde(rename = "lineHeight")]
    _line_height: i64,
    #[serde(rename = "widthCount")]
    width_count: i64,
    #[serde(rename = "exactCount")]
    exact_count: i64,
    mismatches: Vec<VariantMismatch>,
}

#[derive(Clone, Debug, Deserialize)]
struct MatrixSummary {
    #[serde(rename = "corpusId")]
    corpus_id: String,
    title: String,
    browser: String,
    widths: Vec<i64>,
    variants: Vec<VariantResult>,
}

fn parse_input_arg() -> PathBuf {
    std::env::args()
        .find_map(|arg| arg.strip_prefix("--input=").map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("corpus-font-matrix.json"))
}

fn bucket_mismatches(mismatches: &[VariantMismatch]) -> String {
    if mismatches.is_empty() {
        return "exact".to_string();
    }

    let mut buckets: BTreeMap<i64, Vec<i64>> = BTreeMap::new();
    for mismatch in mismatches {
        buckets
            .entry(mismatch.diff_px)
            .or_default()
            .push(mismatch.width);
    }

    buckets
        .into_iter()
        .map(|(diff_px, widths)| {
            format!(
                "{}{}px: {}",
                if diff_px > 0 { "+" } else { "" },
                diff_px,
                widths
                    .into_iter()
                    .map(|width| width.to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        })
        .collect::<Vec<_>>()
        .join(" | ")
}

fn main() {
    let input = parse_input_arg();
    let raw = fs::read_to_string(&input)
        .unwrap_or_else(|error| panic!("read {}: {error}", input.display()));
    let summary: MatrixSummary = serde_json::from_str(&raw)
        .unwrap_or_else(|error| panic!("parse {}: {error}", input.display()));

    println!("{} — {}", summary.corpus_id, summary.title);
    println!("browser: {}", summary.browser);
    println!(
        "widths: {}",
        summary
            .widths
            .iter()
            .map(|width| width.to_string())
            .collect::<Vec<_>>()
            .join(", ")
    );

    for variant in summary.variants {
        println!(
            "  {}: {}/{} exact | {} nonzero",
            variant.label,
            variant.exact_count,
            variant.width_count,
            variant.mismatches.len()
        );
        println!("    {}", bucket_mismatches(&variant.mismatches));
    }
}

#[cfg(test)]
mod tests {
    use super::{VariantMismatch, bucket_mismatches};

    #[test]
    fn buckets_mismatches_by_diff() {
        let text = bucket_mismatches(&[
            VariantMismatch {
                width: 300,
                diff_px: 32,
                _predicted_height: None,
                _actual_height: None,
            },
            VariantMismatch {
                width: 450,
                diff_px: 32,
                _predicted_height: None,
                _actual_height: None,
            },
            VariantMismatch {
                width: 600,
                diff_px: -16,
                _predicted_height: None,
                _actual_height: None,
            },
        ]);
        assert!(text.contains("+32px: 300, 450"));
        assert!(text.contains("-16px: 600"));
    }
}
