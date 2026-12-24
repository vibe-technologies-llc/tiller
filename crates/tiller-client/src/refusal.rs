use serde::Deserialize;

#[derive(Deserialize)]
struct Refused {
    error: Reason,
}

#[derive(Deserialize)]
struct Reason {
    message: String,
}

pub fn words_of_a_refusal(body: &[u8]) -> Option<String> {
    serde_json::from_slice::<Refused>(body)
        .ok()
        .map(|refused| refused.error.message)
        .filter(|words| !words.trim().is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_printers_server_has_words_for_a_refusal() {
        let told = br#"{"error": {"code": 403, "message": "File is loaded", "traceback": ""}}"#;

        assert_eq!(words_of_a_refusal(told).as_deref(), Some("File is loaded"));
        assert_eq!(words_of_a_refusal(b"<html>413</html>"), None);
    }
}
