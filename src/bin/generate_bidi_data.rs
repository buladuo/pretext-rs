use std::{
    collections::{HashMap, HashSet},
    fs,
    path::PathBuf,
};

const GENERATED_TYPES: &[&str] = &[
    "L", "R", "AL", "AN", "EN", "ES", "ET", "CS", "ON", "BN", "B", "S", "WS", "NSM",
];

fn generated_type_codes() -> HashMap<&'static str, u8> {
    GENERATED_TYPES
        .iter()
        .enumerate()
        .map(|(index, value)| (*value, index as u8))
        .collect()
}

fn long_bidi_names() -> HashMap<&'static str, &'static str> {
    HashMap::from([
        ("Left_To_Right", "L"),
        ("Right_To_Left", "R"),
        ("Arabic_Letter", "AL"),
        ("Arabic_Number", "AN"),
        ("European_Number", "EN"),
        ("European_Separator", "ES"),
        ("European_Terminator", "ET"),
        ("Common_Separator", "CS"),
        ("Other_Neutral", "ON"),
        ("Boundary_Neutral", "BN"),
        ("Paragraph_Separator", "B"),
        ("Segment_Separator", "S"),
        ("White_Space", "WS"),
        ("Nonspacing_Mark", "NSM"),
    ])
}

fn bn_projected_types() -> HashSet<&'static str> {
    HashSet::from([
        "LRE", "LRO", "RLE", "RLO", "PDF", "LRI", "RLI", "FSI", "PDI",
    ])
}

fn format_hex(value: u32) -> String {
    format!("0x{:X}", value)
}

fn parse_code_point_range(raw: &str) -> (u32, u32) {
    let mut parts = raw.split("..");
    let start_raw = parts.next().expect("start code point");
    let end_raw = parts.next();
    let start = u32::from_str_radix(start_raw, 16).expect("valid start code point");
    let end = end_raw
        .map(|value| u32::from_str_radix(value, 16).expect("valid end code point"))
        .unwrap_or(start);
    assert!(end >= start, "invalid code point range: {raw}");
    (start, end)
}

fn simplify_bidi_type(raw: &str) -> String {
    let generated_codes = generated_type_codes();
    if generated_codes.contains_key(raw) {
        return raw.to_string();
    }
    if bn_projected_types().contains(raw) {
        return "BN".to_string();
    }
    if let Some(mapped) = long_bidi_names().get(raw) {
        return (*mapped).to_string();
    }
    panic!("unsupported bidi class {raw}");
}

fn detect_repo_root() -> PathBuf {
    let direct = PathBuf::from(".");
    if direct
        .join("pretext/scripts/unicode/DerivedBidiClass-17.0.0.txt")
        .exists()
    {
        return direct;
    }
    panic!("could not find upstream pretext directory from current working directory");
}

fn build_payload(source_text: &str) -> (String, Vec<String>, Vec<(u32, u32, String)>) {
    let source_lines = source_text.lines().collect::<Vec<_>>();
    let version_line = source_lines
        .iter()
        .find(|line| line.starts_with("# DerivedBidiClass-"))
        .expect("unicode version header");
    let unicode_version = version_line
        .strip_prefix("# DerivedBidiClass-")
        .and_then(|line| line.strip_suffix(".txt"))
        .expect("unicode version")
        .to_string();

    let generated_codes = generated_type_codes();
    let default_code = *generated_codes.get("L").expect("L code");
    let mut bidi_codes = vec![default_code; 0x110000];

    for raw_line in source_lines {
        let mut range_text = None;
        let mut type_text = None;

        if raw_line.starts_with("# @missing:") {
            let line = raw_line.trim_start_matches("# @missing:").trim();
            if let Some((range, bidi_type)) = line.split_once(';') {
                range_text = Some(range.trim());
                type_text = Some(bidi_type.trim());
            }
        } else {
            let line = raw_line.split('#').next().unwrap_or_default().trim();
            if line.is_empty() {
                continue;
            }
            if let Some((range, bidi_type)) = line.split_once(';') {
                range_text = Some(range.trim());
                type_text = Some(bidi_type.trim());
            }
        }

        let Some(range_text) = range_text else {
            continue;
        };
        let Some(type_text) = type_text else { continue };
        let (start, end) = parse_code_point_range(range_text);
        let bidi_type = simplify_bidi_type(type_text);
        let bidi_code = *generated_codes
            .get(bidi_type.as_str())
            .expect("generated bidi type code");

        for code_point in start..=end {
            bidi_codes[code_point as usize] = bidi_code;
        }
    }

    let latin1_types = (0..=0xFF)
        .map(|code_point| GENERATED_TYPES[bidi_codes[code_point] as usize].to_string())
        .collect::<Vec<_>>();

    let mut non_latin1_ranges = Vec::new();
    let left_to_right_code = *generated_codes.get("L").expect("L code");
    let mut current_start: Option<u32> = None;
    let mut current_code = 0u8;

    for code_point in 0x100..bidi_codes.len() as u32 {
        let code = bidi_codes[code_point as usize];
        if code == left_to_right_code {
            if let Some(start) = current_start.take() {
                non_latin1_ranges.push((
                    start,
                    code_point - 1,
                    GENERATED_TYPES[current_code as usize].to_string(),
                ));
            }
            continue;
        }

        if current_start.is_none() {
            current_start = Some(code_point);
            current_code = code;
            continue;
        }

        if code != current_code {
            non_latin1_ranges.push((
                current_start.take().expect("range start"),
                code_point - 1,
                GENERATED_TYPES[current_code as usize].to_string(),
            ));
            current_start = Some(code_point);
            current_code = code;
        }
    }

    if let Some(start) = current_start {
        non_latin1_ranges.push((
            start,
            bidi_codes.len() as u32 - 1,
            GENERATED_TYPES[current_code as usize].to_string(),
        ));
    }

    (unicode_version, latin1_types, non_latin1_ranges)
}

fn build_source(
    unicode_version: &str,
    latin1_types: &[String],
    non_latin1_ranges: &[(u32, u32, String)],
    source_label: &str,
) -> String {
    let latin1_rows = latin1_types
        .iter()
        .map(|value| format!("  '{value}'"))
        .collect::<Vec<_>>()
        .join(",\n");
    let range_rows = non_latin1_ranges
        .iter()
        .map(|(start, end, bidi_type)| {
            format!(
                "  [{}, {}, '{}']",
                format_hex(*start),
                format_hex(*end),
                bidi_type
            )
        })
        .collect::<Vec<_>>()
        .join(",\n");

    format!(
        "// Generated by scripts/generate-bidi-data.ts from {source_label}.\n\
// Do not edit by hand. Regenerate with `cargo run --bin generate_bidi_data`.\n\
// Formatting and isolate controls are projected onto `BN` because the rich\n\
// bidi helper consumes a simplified class set and does not model UBA isolates.\n\
\n\
export type GeneratedBidiType =\n\
  | 'L'\n\
  | 'R'\n\
  | 'AL'\n\
  | 'AN'\n\
  | 'EN'\n\
  | 'ES'\n\
  | 'ET'\n\
  | 'CS'\n\
  | 'ON'\n\
  | 'BN'\n\
  | 'B'\n\
  | 'S'\n\
  | 'WS'\n\
  | 'NSM'\n\
\n\
export const unicodeBidiDataVersion = '{unicode_version}'\n\
\n\
export const latin1BidiTypes: readonly GeneratedBidiType[] = [\n\
{latin1_rows},\n\
]\n\
\n\
export const nonLatin1BidiRanges: readonly (readonly [number, number, GeneratedBidiType])[] = [\n\
{range_rows},\n\
]\n"
    )
}

fn main() {
    let repo_root = detect_repo_root();
    let source_file = repo_root.join("pretext/scripts/unicode/DerivedBidiClass-17.0.0.txt");
    let generated_dir = repo_root.join("pretext/src/generated");
    let output_path = generated_dir.join("bidi-data.ts");

    let source_text = fs::read_to_string(&source_file)
        .unwrap_or_else(|error| panic!("read {}: {error}", source_file.display()));
    let (unicode_version, latin1_types, non_latin1_ranges) = build_payload(&source_text);
    let next_source = build_source(
        &unicode_version,
        &latin1_types,
        &non_latin1_ranges,
        "scripts/unicode/DerivedBidiClass-17.0.0.txt",
    );

    if std::env::args().any(|arg| arg == "--check") {
        let current_source = fs::read_to_string(&output_path)
            .unwrap_or_else(|error| panic!("read {}: {error}", output_path.display()));
        if current_source != next_source {
            panic!("generated bidi data is stale: {}", output_path.display());
        }
        println!("Generated bidi data is up to date ({unicode_version}).");
        return;
    }

    fs::create_dir_all(&generated_dir)
        .unwrap_or_else(|error| panic!("create {}: {error}", generated_dir.display()));
    fs::write(&output_path, next_source)
        .unwrap_or_else(|error| panic!("write {}: {error}", output_path.display()));
    println!("Wrote {} ({unicode_version}).", output_path.display());
}

#[cfg(test)]
mod tests {
    use super::{build_payload, format_hex, parse_code_point_range, simplify_bidi_type};

    #[test]
    fn parses_single_code_point_range() {
        assert_eq!(parse_code_point_range("0041"), (0x41, 0x41));
    }

    #[test]
    fn parses_spanning_code_point_range() {
        assert_eq!(parse_code_point_range("0041..0043"), (0x41, 0x43));
    }

    #[test]
    fn projects_isolate_types_to_bn() {
        assert_eq!(simplify_bidi_type("RLI"), "BN");
    }

    #[test]
    fn formats_hex_in_uppercase() {
        assert_eq!(format_hex(0x2ebf0), "0x2EBF0");
    }

    #[test]
    fn builds_payload_from_minimal_source() {
        let source = "# DerivedBidiClass-17.0.0.txt\n0041 ; L\n0600 ; AL\n";
        let (version, latin1, non_latin1) = build_payload(source);
        assert_eq!(version, "17.0.0");
        assert_eq!(latin1[0x41], "L");
        assert!(
            non_latin1
                .iter()
                .any(|(start, end, bidi_type)| *start <= 0x600
                    && *end >= 0x600
                    && bidi_type == "AL")
        );
    }
}
