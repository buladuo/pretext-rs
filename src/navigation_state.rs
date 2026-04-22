#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavigationPhase {
    Loading,
    Measuring,
    Posting,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NavigationPhaseState {
    pub phase: NavigationPhase,
    pub request_id: Option<String>,
}

fn percent_encode(input: &str) -> String {
    let mut encoded = String::new();
    for byte in input.bytes() {
        let ch = byte as char;
        if ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.' | '~') {
            encoded.push(ch);
        } else {
            encoded.push('%');
            encoded.push_str(&format!("{byte:02X}"));
        }
    }
    encoded
}

fn percent_decode(input: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(input.len());
    let raw = input.as_bytes();
    let mut i = 0usize;
    while i < raw.len() {
        if raw[i] == b'%' {
            if i + 2 >= raw.len() {
                return None;
            }
            let hex = std::str::from_utf8(&raw[i + 1..i + 3]).ok()?;
            let value = u8::from_str_radix(hex, 16).ok()?;
            bytes.push(value);
            i += 3;
            continue;
        }
        bytes.push(raw[i]);
        i += 1;
    }
    String::from_utf8(bytes).ok()
}

fn get_hash_params(url_or_hash: &str) -> Vec<(String, String)> {
    let hash = match url_or_hash.split_once('#') {
        Some((_, hash)) => hash,
        None => url_or_hash,
    };
    hash.split('&')
        .filter(|part| !part.is_empty())
        .filter_map(|part| {
            let (key, value) = part.split_once('=').unwrap_or((part, ""));
            Some((percent_decode(key)?, percent_decode(value)?))
        })
        .collect()
}

fn phase_as_str(phase: NavigationPhase) -> &'static str {
    match phase {
        NavigationPhase::Loading => "loading",
        NavigationPhase::Measuring => "measuring",
        NavigationPhase::Posting => "posting",
    }
}

pub fn build_navigation_phase_hash(phase: NavigationPhase, request_id: Option<&str>) -> String {
    let mut hash = format!("#phase={}", percent_encode(phase_as_str(phase)));
    if let Some(request_id) = request_id {
        hash.push('&');
        hash.push_str("requestId=");
        hash.push_str(&percent_encode(request_id));
    }
    hash
}

pub fn build_navigation_report_hash(report_json: &str) -> String {
    format!("#report={}", percent_encode(report_json))
}

pub fn read_navigation_report_text(url_or_hash: &str) -> String {
    get_hash_params(url_or_hash)
        .into_iter()
        .find_map(|(key, value)| (key == "report").then_some(value))
        .unwrap_or_default()
}

pub fn read_navigation_phase_state(url_or_hash: &str) -> Option<NavigationPhaseState> {
    let mut phase = None;
    let mut request_id = None;
    for (key, value) in get_hash_params(url_or_hash) {
        match key.as_str() {
            "phase" => {
                phase = match value.as_str() {
                    "loading" => Some(NavigationPhase::Loading),
                    "measuring" => Some(NavigationPhase::Measuring),
                    "posting" => Some(NavigationPhase::Posting),
                    _ => None,
                };
            }
            "requestId" => request_id = Some(value),
            _ => {}
        }
    }

    Some(NavigationPhaseState {
        phase: phase?,
        request_id,
    })
}

#[cfg(test)]
mod tests {
    use super::{
        NavigationPhase, build_navigation_phase_hash, build_navigation_report_hash,
        read_navigation_phase_state, read_navigation_report_text,
    };

    #[test]
    fn phase_hash_round_trips() {
        let hash = build_navigation_phase_hash(NavigationPhase::Measuring, Some("abc 123"));
        let state = read_navigation_phase_state(&hash).expect("phase state");
        assert_eq!(state.phase, NavigationPhase::Measuring);
        assert_eq!(state.request_id.as_deref(), Some("abc 123"));
    }

    #[test]
    fn report_hash_round_trips() {
        let report = r#"{"status":"ready"}"#;
        let hash = build_navigation_report_hash(report);
        assert_eq!(read_navigation_report_text(&hash), report);
    }
}
