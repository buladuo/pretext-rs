use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize)]
struct AccuracySnapshot {
    total: Option<u64>,
    #[serde(rename = "matchCount")]
    match_count: Option<u64>,
    #[serde(rename = "mismatchCount")]
    mismatch_count: Option<u64>,
}

#[derive(Clone, Debug, Deserialize)]
struct SweepMismatch {
    width: i64,
    #[serde(rename = "diffPx")]
    diff_px: i64,
}

#[derive(Clone, Debug, Deserialize)]
struct SweepSummary {
    #[serde(rename = "corpusId")]
    corpus_id: String,
    language: String,
    title: String,
    start: i64,
    end: i64,
    #[serde(rename = "widthCount")]
    width_count: i64,
    #[serde(rename = "exactCount")]
    exact_count: i64,
    mismatches: Option<Vec<SweepMismatch>>,
}

#[derive(Clone, Debug)]
struct CorpusDashboardMeta {
    id: &'static str,
    notes: &'static str,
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
struct AnchorMismatch {
    width: i64,
    #[serde(rename = "diffPx")]
    diff_px: i64,
}

#[derive(Clone, Debug, Serialize)]
struct AnchorSummary {
    #[serde(rename = "exactWidths")]
    exact_widths: Vec<i64>,
    mismatches: Vec<AnchorMismatch>,
}

#[derive(Clone, Debug, Serialize)]
struct Step10Summary {
    #[serde(rename = "exactCount")]
    exact_count: i64,
    #[serde(rename = "widthCount")]
    width_count: i64,
}

#[derive(Clone, Debug, Serialize)]
struct FineSweepNoteResultExactCount {
    kind: &'static str,
    #[serde(rename = "exactCount")]
    exact_count: i64,
    #[serde(rename = "widthCount")]
    width_count: i64,
}

#[derive(Clone, Debug, Serialize)]
struct FineSweepNoteResultLabel {
    kind: &'static str,
    label: &'static str,
}

#[derive(Clone, Debug, Serialize)]
#[serde(untagged)]
enum FineSweepNoteResult {
    ExactCount(FineSweepNoteResultExactCount),
    Label(FineSweepNoteResultLabel),
}

#[derive(Clone, Debug, Serialize)]
struct FineSweepNote {
    #[serde(rename = "corpusId")]
    corpus_id: &'static str,
    result: FineSweepNoteResult,
    notes: &'static str,
}

#[derive(Clone, Debug, Serialize)]
struct FontMatrixNote {
    #[serde(rename = "corpusId")]
    corpus_id: &'static str,
    status: &'static str,
    notes: &'static str,
}

#[derive(Clone, Debug, Serialize)]
struct DashboardCorpusEntry {
    id: &'static str,
    title: String,
    language: String,
    #[serde(rename = "chromeAnchors")]
    chrome_anchors: Option<AnchorSummary>,
    #[serde(rename = "safariAnchors")]
    safari_anchors: Option<AnchorSummary>,
    #[serde(rename = "chromeStep10")]
    chrome_step10: Option<Step10Summary>,
    #[serde(rename = "safariStep10")]
    safari_step10: Option<Step10Summary>,
    notes: &'static str,
}

#[derive(Clone, Debug, Serialize)]
struct DashboardSourcesAccuracy {
    chrome: &'static str,
    safari: &'static str,
    firefox: &'static str,
}

#[derive(Clone, Debug, Serialize)]
struct DashboardSources {
    accuracy: DashboardSourcesAccuracy,
    #[serde(rename = "chromeStep10")]
    chrome_step10: &'static str,
    #[serde(rename = "safariStep10")]
    safari_step10: &'static str,
    taxonomy: &'static str,
}

#[derive(Clone, Debug, Serialize)]
struct BrowserRegressionGate {
    chrome: AccuracySummary,
    safari: AccuracySummary,
    firefox: AccuracySummary,
}

#[derive(Clone, Debug, Serialize)]
struct CorpusDashboard {
    #[serde(rename = "generatedAt")]
    generated_at: String,
    sources: DashboardSources,
    #[serde(rename = "browserRegressionGate")]
    browser_regression_gate: BrowserRegressionGate,
    #[serde(rename = "productShaped")]
    product_shaped: Vec<DashboardCorpusEntry>,
    #[serde(rename = "longForm")]
    long_form: Vec<DashboardCorpusEntry>,
    #[serde(rename = "fineSweepNotes")]
    fine_sweep_notes: Vec<FineSweepNote>,
    #[serde(rename = "fontMatrixNotes")]
    font_matrix_notes: Vec<FontMatrixNote>,
}

const ANCHOR_WIDTHS: &[i64] = &[300, 600, 800];

const PRODUCT_SHAPED: &[CorpusDashboardMeta] = &[CorpusDashboardMeta {
    id: "mixed-app-text",
    notes: "remaining Chrome-only `710px` miss is SHY / extractor-sensitive; Safari is exact there again in height/line count",
}];

const LONG_FORM: &[CorpusDashboardMeta] = &[
    CorpusDashboardMeta {
        id: "en-gatsby-opening",
        notes: "English long-form canary; broad narrow-width negative field with one local positive flip",
    },
    CorpusDashboardMeta {
        id: "ja-kumo-no-ito",
        notes: "second Japanese canary; same broad one-line positive edge-fit field as `羅生門`, but smaller",
    },
    CorpusDashboardMeta {
        id: "ja-rashomon",
        notes: "real Japanese canary; remaining field is mostly opening-quote / punctuation compression plus a few one-line edge fits",
    },
    CorpusDashboardMeta {
        id: "ko-unsu-joh-eun-nal",
        notes: "Korean step10 sweep is clean",
    },
    CorpusDashboardMeta {
        id: "ko-sonagi",
        notes: "second Korean canary; step10 sweep is clean",
    },
    CorpusDashboardMeta {
        id: "zh-guxiang",
        notes: "second Chinese canary; same Chrome-positive / Safari-clean split as `祝福`, but slightly healthier overall",
    },
    CorpusDashboardMeta {
        id: "zh-zhufu",
        notes: "real Chinese canary; broad positive one-line field in Chrome, exact Safari anchors",
    },
    CorpusDashboardMeta {
        id: "th-nithan-vetal-story-1",
        notes: "two remaining step10 one-line misses",
    },
    CorpusDashboardMeta {
        id: "th-nithan-vetal-story-7",
        notes: "second Thai canary stays healthy",
    },
    CorpusDashboardMeta {
        id: "km-prachum-reuang-preng-khmer-volume-7-stories-1-10",
        notes: "step10 sweep is fully exact on this machine",
    },
    CorpusDashboardMeta {
        id: "my-cunning-heron-teacher",
        notes: "real residual Myanmar canary; quote/follower and phrase-break classes remain",
    },
    CorpusDashboardMeta {
        id: "my-bad-deeds-return-to-you-teacher",
        notes: "healthier than the first Myanmar text, but still shows the same broad quote+follower class in Chrome",
    },
    CorpusDashboardMeta {
        id: "ur-chughd",
        notes: "real Nastaliq/Naskh canary; broad negative field at narrow widths and local shaping/context drift",
    },
    CorpusDashboardMeta {
        id: "hi-eidgah",
        notes: "Hindi step10 sweep is clean",
    },
    CorpusDashboardMeta {
        id: "ar-risalat-al-ghufran-part-1",
        notes: "Arabic step10 sweep is clean; fine sweep still has a small positive one-line field",
    },
    CorpusDashboardMeta {
        id: "ar-al-bukhala",
        notes: "large second Arabic canary; anchors are clean",
    },
    CorpusDashboardMeta {
        id: "he-masaot-binyamin-metudela",
        notes: "Hebrew step10 sweep is clean",
    },
];

fn fine_sweep_notes() -> Vec<FineSweepNote> {
    vec![
        FineSweepNote {
            corpus_id: "ar-risalat-al-ghufran-part-1",
            result: FineSweepNoteResult::ExactCount(FineSweepNoteResultExactCount {
                kind: "exact_count",
                exact_count: 594,
                width_count: 601,
            }),
            notes: "remaining misses are one-line positive edge-fit cases",
        },
        FineSweepNote {
            corpus_id: "my-cunning-heron-teacher",
            result: FineSweepNoteResult::Label(FineSweepNoteResultLabel {
                kind: "not_fully_mapped",
                label: "not fully mapped at `step=1`",
            }),
            notes: "current useful sentinels are the shared `350` and `690` classes",
        },
        FineSweepNote {
            corpus_id: "ur-chughd",
            result: FineSweepNoteResult::Label(FineSweepNoteResultLabel {
                kind: "not_fully_mapped",
                label: "not fully mapped at `step=1`",
            }),
            notes: "first narrow-width mismatch shows real local width/context drift, not dirty data",
        },
    ]
}

fn font_matrix_notes() -> Vec<FontMatrixNote> {
    vec![
        FontMatrixNote {
            corpus_id: "ja-kumo-no-ito",
            status: "sampled matrix has a small field",
            notes: "`Hiragino Mincho ProN` had `+32px` at `450px`; `Hiragino Sans` was `5/5 exact`",
        },
        FontMatrixNote {
            corpus_id: "ja-rashomon",
            status: "sampled matrix has small field",
            notes: "`Hiragino Mincho ProN` was `3/5 exact`; `Hiragino Sans` improved to `4/5 exact`, but `450px` still missed",
        },
        FontMatrixNote {
            corpus_id: "ko-unsu-joh-eun-nal",
            status: "clean on sampled matrix",
            notes: "`Apple SD Gothic Neo`, `AppleMyungjo`",
        },
        FontMatrixNote {
            corpus_id: "ko-sonagi",
            status: "clean on sampled matrix",
            notes: "`Apple SD Gothic Neo`, `AppleMyungjo`",
        },
        FontMatrixNote {
            corpus_id: "zh-guxiang",
            status: "sampled matrix has a real font split",
            notes: "`Songti SC` had `+64px` at `300` and `+32px` at `450`; `PingFang SC` improved `450` but still missed `300`",
        },
        FontMatrixNote {
            corpus_id: "zh-zhufu",
            status: "sampled matrix has a real font split",
            notes: "`Songti SC` was `3/5 exact`; `PingFang SC` widened the positive field to `300 / 450 / 600`",
        },
        FontMatrixNote {
            corpus_id: "th-nithan-vetal-story-1",
            status: "clean on sampled matrix",
            notes: "`Thonburi`, `Ayuthaya`",
        },
        FontMatrixNote {
            corpus_id: "th-nithan-vetal-story-7",
            status: "clean on sampled matrix",
            notes: "`Thonburi`, `Ayuthaya`",
        },
        FontMatrixNote {
            corpus_id: "km-prachum-reuang-preng-khmer-volume-7-stories-1-10",
            status: "clean on sampled matrix",
            notes: "`Khmer Sangam MN`, `Khmer MN`",
        },
        FontMatrixNote {
            corpus_id: "hi-eidgah",
            status: "clean on sampled matrix",
            notes: "`Kohinoor Devanagari`, `Devanagari Sangam MN`, `ITF Devanagari`",
        },
        FontMatrixNote {
            corpus_id: "ar-risalat-al-ghufran-part-1",
            status: "clean on sampled matrix",
            notes: "`Geeza Pro`, `SF Arabic`, `Arial`",
        },
        FontMatrixNote {
            corpus_id: "he-masaot-binyamin-metudela",
            status: "clean on sampled matrix",
            notes: "`Times New Roman`, `SF Hebrew`",
        },
        FontMatrixNote {
            corpus_id: "my-cunning-heron-teacher",
            status: "clean on sampled matrix",
            notes: "`Myanmar MN`, `Myanmar Sangam MN`, `Noto Sans Myanmar`",
        },
        FontMatrixNote {
            corpus_id: "my-bad-deeds-return-to-you-teacher",
            status: "one sampled miss",
            notes: "`Myanmar Sangam MN` had `-32px` at `300px`; `Myanmar MN` and `Noto Sans Myanmar` stayed exact",
        },
        FontMatrixNote {
            corpus_id: "ur-chughd",
            status: "sampled matrix has a real narrow field",
            notes: "`Noto Nastaliq Urdu` was `2/5 exact`; `Geeza Pro` improved to `3/5 exact` but kept the same narrow negative field",
        },
    ]
}

fn parse_output_arg() -> String {
    std::env::args()
        .find_map(|arg| arg.strip_prefix("--output=").map(ToOwned::to_owned))
        .unwrap_or_else(|| "corpora/dashboard.json".to_string())
}

fn detect_data_root() -> PathBuf {
    let direct = PathBuf::from(".");
    if direct.join("corpora/chrome-step10.json").exists()
        && direct.join("accuracy/chrome.json").exists()
    {
        return direct;
    }

    let nested = PathBuf::from("pretext");
    if nested.join("corpora/chrome-step10.json").exists()
        && nested.join("accuracy/chrome.json").exists()
    {
        return nested;
    }

    panic!("could not find accuracy/corpora data root in . or ./pretext")
}

fn load_json<T: for<'de> Deserialize<'de>>(path: &Path) -> T {
    let contents = fs::read_to_string(path)
        .unwrap_or_else(|error| panic!("failed to read {}: {error}", path.display()));
    serde_json::from_str(&contents)
        .unwrap_or_else(|error| panic!("failed to parse {}: {error}", path.display()))
}

fn summarize_accuracy(snapshot: AccuracySnapshot) -> AccuracySummary {
    AccuracySummary {
        total: snapshot.total.unwrap_or(0),
        match_count: snapshot.match_count.unwrap_or(0),
        mismatch_count: snapshot.mismatch_count.unwrap_or(0),
    }
}

fn index_sweep_summaries(summaries: Vec<SweepSummary>) -> HashMap<String, SweepSummary> {
    summaries
        .into_iter()
        .map(|summary| (summary.corpus_id.clone(), summary))
        .collect()
}

fn summarize_step10_anchors(summary: Option<&SweepSummary>) -> Option<AnchorSummary> {
    let summary = summary?;

    let mismatches_by_width: HashMap<i64, i64> = summary
        .mismatches
        .clone()
        .unwrap_or_default()
        .into_iter()
        .map(|row| (row.width, row.diff_px))
        .collect();

    let mut exact_widths = Vec::new();
    let mut mismatches = Vec::new();

    for width in ANCHOR_WIDTHS {
        if *width < summary.start || *width > summary.end {
            continue;
        }
        match mismatches_by_width.get(width).copied() {
            None | Some(0) => exact_widths.push(*width),
            Some(diff_px) => mismatches.push(AnchorMismatch {
                width: *width,
                diff_px,
            }),
        }
    }

    Some(AnchorSummary {
        exact_widths,
        mismatches,
    })
}

fn corpus_entry(
    meta: &CorpusDashboardMeta,
    chrome: &HashMap<String, SweepSummary>,
    safari: &HashMap<String, SweepSummary>,
) -> DashboardCorpusEntry {
    let chrome_summary = chrome.get(meta.id);
    let safari_summary = safari.get(meta.id);

    DashboardCorpusEntry {
        id: meta.id,
        title: chrome_summary
            .map(|summary| summary.title.clone())
            .unwrap_or_else(|| meta.id.to_string()),
        language: chrome_summary
            .map(|summary| summary.language.clone())
            .unwrap_or_default(),
        chrome_anchors: summarize_step10_anchors(chrome_summary),
        safari_anchors: summarize_step10_anchors(safari_summary),
        chrome_step10: chrome_summary.map(|summary| Step10Summary {
            exact_count: summary.exact_count,
            width_count: summary.width_count,
        }),
        safari_step10: safari_summary.map(|summary| Step10Summary {
            exact_count: summary.exact_count,
            width_count: summary.width_count,
        }),
        notes: meta.notes,
    }
}

fn write_json(path: &Path, dashboard: &CorpusDashboard) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .unwrap_or_else(|error| panic!("failed to create {}: {error}", parent.display()));
    }
    let json = serde_json::to_string_pretty(dashboard).expect("serialize dashboard");
    fs::write(path, format!("{json}\n"))
        .unwrap_or_else(|error| panic!("failed to write {}: {error}", path.display()));
}

fn build_dashboard(base_dir: &Path) -> CorpusDashboard {
    let chrome_step10: Vec<SweepSummary> = load_json(&base_dir.join("corpora/chrome-step10.json"));
    let safari_step10: Vec<SweepSummary> = load_json(&base_dir.join("corpora/safari-step10.json"));
    let chrome_accuracy: AccuracySnapshot = load_json(&base_dir.join("accuracy/chrome.json"));
    let safari_accuracy: AccuracySnapshot = load_json(&base_dir.join("accuracy/safari.json"));
    let firefox_accuracy: AccuracySnapshot = load_json(&base_dir.join("accuracy/firefox.json"));

    let chrome_by_corpus = index_sweep_summaries(chrome_step10);
    let safari_by_corpus = index_sweep_summaries(safari_step10);

    CorpusDashboard {
        generated_at: chrono_like_timestamp(),
        sources: DashboardSources {
            accuracy: DashboardSourcesAccuracy {
                chrome: "accuracy/chrome.json",
                safari: "accuracy/safari.json",
                firefox: "accuracy/firefox.json",
            },
            chrome_step10: "corpora/chrome-step10.json",
            safari_step10: "corpora/safari-step10.json",
            taxonomy: "corpora/TAXONOMY.md",
        },
        browser_regression_gate: BrowserRegressionGate {
            chrome: summarize_accuracy(chrome_accuracy),
            safari: summarize_accuracy(safari_accuracy),
            firefox: summarize_accuracy(firefox_accuracy),
        },
        product_shaped: PRODUCT_SHAPED
            .iter()
            .map(|meta| corpus_entry(meta, &chrome_by_corpus, &safari_by_corpus))
            .collect(),
        long_form: LONG_FORM
            .iter()
            .map(|meta| corpus_entry(meta, &chrome_by_corpus, &safari_by_corpus))
            .collect(),
        fine_sweep_notes: fine_sweep_notes(),
        font_matrix_notes: font_matrix_notes(),
    }
}

fn chrono_like_timestamp() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock before unix epoch")
        .as_secs();
    format!("{seconds}")
}

fn main() {
    let repo_root = detect_data_root();
    let output = parse_output_arg();
    let dashboard = build_dashboard(&repo_root);
    write_json(Path::new(&output), &dashboard);
    println!("wrote {output}");
}

#[cfg(test)]
mod tests {
    use super::{
        AccuracySnapshot, SweepMismatch, SweepSummary, summarize_accuracy, summarize_step10_anchors,
    };

    #[test]
    fn accuracy_summary_defaults_missing_counts() {
        let summary = summarize_accuracy(AccuracySnapshot {
            total: None,
            match_count: Some(5),
            mismatch_count: None,
        });
        assert_eq!(summary.total, 0);
        assert_eq!(summary.match_count, 5);
        assert_eq!(summary.mismatch_count, 0);
    }

    #[test]
    fn step10_anchor_summary_collects_exact_and_mismatch_widths() {
        let summary = SweepSummary {
            corpus_id: "sample".into(),
            language: "en".into(),
            title: "Sample".into(),
            start: 300,
            end: 900,
            width_count: 61,
            exact_count: 60,
            mismatches: Some(vec![SweepMismatch {
                width: 600,
                diff_px: -26,
            }]),
        };
        let anchors = summarize_step10_anchors(Some(&summary)).expect("anchors");
        assert!(anchors.exact_widths.contains(&300));
        assert!(anchors.exact_widths.contains(&800));
        assert_eq!(anchors.mismatches.len(), 1);
        assert_eq!(anchors.mismatches[0].width, 600);
    }
}
