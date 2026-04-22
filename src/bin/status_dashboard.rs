use std::{collections::HashMap, fs, path::Path};

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize)]
struct AccuracyReport {
    total: Option<u64>,
    #[serde(rename = "matchCount")]
    match_count: Option<u64>,
    #[serde(rename = "mismatchCount")]
    mismatch_count: Option<u64>,
}

#[derive(Clone, Debug, Deserialize)]
struct BenchmarkResult {
    label: String,
    ms: f64,
    desc: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct CorpusBenchmarkResult {
    id: String,
    label: String,
    font: String,
    chars: u64,
    #[serde(rename = "analysisSegments")]
    analysis_segments: u64,
    segments: u64,
    #[serde(rename = "breakableSegments")]
    breakable_segments: u64,
    width: f64,
    #[serde(rename = "lineCount")]
    line_count: u64,
    #[serde(rename = "analysisMs")]
    analysis_ms: f64,
    #[serde(rename = "measureMs")]
    measure_ms: f64,
    #[serde(rename = "prepareMs")]
    prepare_ms: f64,
    #[serde(rename = "layoutMs")]
    layout_ms: f64,
}

#[derive(Clone, Debug, Deserialize)]
struct BenchmarkReport {
    results: Option<Vec<BenchmarkResult>>,
    #[serde(rename = "richResults")]
    rich_results: Option<Vec<BenchmarkResult>>,
    #[serde(rename = "richInlineResults")]
    rich_inline_results: Option<Vec<BenchmarkResult>>,
    #[serde(rename = "richPreWrapResults")]
    rich_pre_wrap_results: Option<Vec<BenchmarkResult>>,
    #[serde(rename = "richLongResults")]
    rich_long_results: Option<Vec<BenchmarkResult>>,
    #[serde(rename = "corpusResults")]
    corpus_results: Option<Vec<CorpusBenchmarkResult>>,
}

#[derive(Clone, Debug, Serialize)]
struct AccuracySummary {
    total: u64,
    #[serde(rename = "matchCount")]
    match_count: u64,
    #[serde(rename = "mismatchCount")]
    mismatch_count: u64,
}

#[derive(Clone, Debug, Serialize)]
struct BenchmarkSummary {
    #[serde(rename = "topLevel")]
    top_level: HashMap<String, BenchmarkSummaryEntry>,
    #[serde(rename = "richShared")]
    rich_shared: HashMap<String, BenchmarkSummaryEntry>,
    #[serde(rename = "richInline")]
    rich_inline: HashMap<String, BenchmarkSummaryEntry>,
    #[serde(rename = "richPreWrap")]
    rich_pre_wrap: HashMap<String, BenchmarkSummaryEntry>,
    #[serde(rename = "richLong")]
    rich_long: HashMap<String, BenchmarkSummaryEntry>,
    #[serde(rename = "longFormCorpusStress")]
    long_form_corpus_stress: Vec<CorpusBenchmarkResult>,
}

#[derive(Clone, Debug, Serialize)]
struct BenchmarkSummaryEntry {
    ms: f64,
    desc: String,
}

#[derive(Clone, Debug, Serialize)]
struct SourcesAccuracy {
    chrome: &'static str,
    safari: &'static str,
    firefox: &'static str,
}

#[derive(Clone, Debug, Serialize)]
struct SourcesBenchmarks {
    chrome: &'static str,
    safari: &'static str,
}

#[derive(Clone, Debug, Serialize)]
struct Sources {
    accuracy: SourcesAccuracy,
    benchmarks: SourcesBenchmarks,
    corpora: &'static str,
}

#[derive(Clone, Debug, Serialize)]
struct BrowserAccuracy {
    chrome: AccuracySummary,
    safari: AccuracySummary,
    firefox: AccuracySummary,
}

#[derive(Clone, Debug, Serialize)]
struct Dashboard {
    #[serde(rename = "generatedAt")]
    generated_at: String,
    sources: Sources,
    #[serde(rename = "browserAccuracy")]
    browser_accuracy: BrowserAccuracy,
    benchmarks: DashboardBenchmarks,
}

#[derive(Clone, Debug, Serialize)]
struct DashboardBenchmarks {
    chrome: BenchmarkSummary,
    safari: BenchmarkSummary,
}

fn parse_output_arg() -> String {
    std::env::args()
        .find_map(|arg| arg.strip_prefix("--output=").map(ToOwned::to_owned))
        .unwrap_or_else(|| "status/dashboard.json".to_string())
}

fn detect_data_root() -> std::path::PathBuf {
    let direct = std::path::PathBuf::from(".");
    if direct.join("accuracy/chrome.json").exists()
        && direct.join("benchmarks/chrome.json").exists()
    {
        return direct;
    }

    let nested = std::path::PathBuf::from("pretext");
    if nested.join("accuracy/chrome.json").exists()
        && nested.join("benchmarks/chrome.json").exists()
    {
        return nested;
    }

    panic!("could not find accuracy/benchmarks data root in . or ./pretext")
}

fn load_json<T: for<'de> Deserialize<'de>>(path: &Path) -> T {
    let contents = fs::read_to_string(path)
        .unwrap_or_else(|error| panic!("failed to read {}: {error}", path.display()));
    serde_json::from_str(&contents)
        .unwrap_or_else(|error| panic!("failed to parse {}: {error}", path.display()))
}

fn summarize_accuracy(report: AccuracyReport) -> AccuracySummary {
    AccuracySummary {
        total: report.total.unwrap_or(0),
        match_count: report.match_count.unwrap_or(0),
        mismatch_count: report.mismatch_count.unwrap_or(0),
    }
}

fn index_results(results: Option<Vec<BenchmarkResult>>) -> HashMap<String, BenchmarkSummaryEntry> {
    results
        .unwrap_or_default()
        .into_iter()
        .map(|result| {
            (
                result.label,
                BenchmarkSummaryEntry {
                    ms: result.ms,
                    desc: result.desc,
                },
            )
        })
        .collect()
}

fn build_benchmark_summary(report: BenchmarkReport) -> BenchmarkSummary {
    BenchmarkSummary {
        top_level: index_results(report.results),
        rich_shared: index_results(report.rich_results),
        rich_inline: index_results(report.rich_inline_results),
        rich_pre_wrap: index_results(report.rich_pre_wrap_results),
        rich_long: index_results(report.rich_long_results),
        long_form_corpus_stress: report.corpus_results.unwrap_or_default(),
    }
}

fn timestamp() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock before unix epoch")
        .as_secs()
        .to_string()
}

fn write_json(path: &Path, dashboard: &Dashboard) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .unwrap_or_else(|error| panic!("failed to create {}: {error}", parent.display()));
    }
    let json = serde_json::to_string_pretty(dashboard).expect("serialize dashboard");
    fs::write(path, format!("{json}\n"))
        .unwrap_or_else(|error| panic!("failed to write {}: {error}", path.display()));
}

fn main() {
    let output = parse_output_arg();
    let data_root = detect_data_root();

    let chrome_accuracy: AccuracyReport = load_json(&data_root.join("accuracy/chrome.json"));
    let safari_accuracy: AccuracyReport = load_json(&data_root.join("accuracy/safari.json"));
    let firefox_accuracy: AccuracyReport = load_json(&data_root.join("accuracy/firefox.json"));
    let chrome_benchmarks: BenchmarkReport = load_json(&data_root.join("benchmarks/chrome.json"));
    let safari_benchmarks: BenchmarkReport = load_json(&data_root.join("benchmarks/safari.json"));

    let dashboard = Dashboard {
        generated_at: timestamp(),
        sources: Sources {
            accuracy: SourcesAccuracy {
                chrome: "accuracy/chrome.json",
                safari: "accuracy/safari.json",
                firefox: "accuracy/firefox.json",
            },
            benchmarks: SourcesBenchmarks {
                chrome: "benchmarks/chrome.json",
                safari: "benchmarks/safari.json",
            },
            corpora: "corpora/dashboard.json",
        },
        browser_accuracy: BrowserAccuracy {
            chrome: summarize_accuracy(chrome_accuracy),
            safari: summarize_accuracy(safari_accuracy),
            firefox: summarize_accuracy(firefox_accuracy),
        },
        benchmarks: DashboardBenchmarks {
            chrome: build_benchmark_summary(chrome_benchmarks),
            safari: build_benchmark_summary(safari_benchmarks),
        },
    };

    write_json(Path::new(&output), &dashboard);
    println!("wrote {output}");
}

#[cfg(test)]
mod tests {
    use super::{
        AccuracyReport, BenchmarkReport, BenchmarkResult, index_results, summarize_accuracy,
    };

    #[test]
    fn summarize_accuracy_defaults_missing_counts() {
        let summary = summarize_accuracy(AccuracyReport {
            total: None,
            match_count: Some(7),
            mismatch_count: None,
        });
        assert_eq!(summary.total, 0);
        assert_eq!(summary.match_count, 7);
        assert_eq!(summary.mismatch_count, 0);
    }

    #[test]
    fn index_results_uses_labels_as_keys() {
        let indexed = index_results(Some(vec![BenchmarkResult {
            label: "prepare".into(),
            ms: 1.25,
            desc: "prepare benchmark".into(),
        }]));
        assert_eq!(indexed.get("prepare").map(|entry| entry.ms), Some(1.25));
    }

    #[test]
    fn empty_benchmark_report_is_supported() {
        let report = BenchmarkReport {
            results: None,
            rich_results: None,
            rich_inline_results: None,
            rich_pre_wrap_results: None,
            rich_long_results: None,
            corpus_results: None,
        };
        assert!(super::build_benchmark_summary(report).top_level.is_empty());
    }
}
