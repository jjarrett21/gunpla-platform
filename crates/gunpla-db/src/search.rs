//! Query parsing for kit search (grade tokens and text tokens).

use unicode_normalization::UnicodeNormalization;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedQuery {
    pub grade: Option<String>,
    pub tokens: Vec<String>,
}

fn canonical_grade(token: &str) -> Option<&'static str> {
    match token {
        "hg" => Some("HG"),
        "rg" => Some("RG"),
        "mg" => Some("MG"),
        "pg" => Some("PG"),
        "eg" => Some("EG"),
        "sd" => Some("SD"),
        "mgsd" => Some("MGSD"),
        "mgex" => Some("MGEX"),
        "fm" => Some("FM"),
        "re100" => Some("RE/100"),
        "hirm" => Some("HiRM"),
        _ => None,
    }
}

fn nfkc_lower(raw: &str) -> String {
    raw.chars().nfkc().collect::<String>().to_lowercase()
}

/// NFKC + lowercase, split on non-alphanumerics, extract the first grade token.
pub fn parse_query(raw: &str) -> ParsedQuery {
    let lower = nfkc_lower(raw);
    let parts: Vec<&str> = lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect();

    let mut grade = None;
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < parts.len() {
        if grade.is_none() {
            if parts[i] == "re" && i + 1 < parts.len() && parts[i + 1] == "100" {
                grade = Some("RE/100".to_string());
                i += 2;
                continue;
            }
            if let Some(g) = canonical_grade(parts[i]) {
                grade = Some(g.to_string());
                i += 1;
                continue;
            }
        }
        tokens.push(parts[i].to_string());
        i += 1;
    }

    ParsedQuery { grade, tokens }
}

/// Escape `%`, `_`, and `\` for use in SQL `LIKE` patterns with `ESCAPE '\'`).
pub fn escape_like(raw: &str) -> String {
    raw.replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_mg_zaku() {
        let p = parse_query("mg zaku");
        assert_eq!(p.grade.as_deref(), Some("MG"));
        assert_eq!(p.tokens, ["zaku"]);
    }

    #[test]
    fn parse_re100_hammer() {
        let p = parse_query("RE/100 hammer");
        assert_eq!(p.grade.as_deref(), Some("RE/100"));
        assert_eq!(p.tokens, ["hammer"]);
    }

    #[test]
    fn parse_only_punctuation() {
        let p = parse_query("--  /");
        assert!(p.grade.is_none());
        assert!(p.tokens.is_empty());
    }

    #[test]
    fn parse_first_grade_only() {
        let p = parse_query("hg mg aerial");
        assert_eq!(p.grade.as_deref(), Some("HG"));
        assert_eq!(p.tokens, vec!["mg", "aerial"]);
    }

    #[test]
    fn parse_re100_one_token() {
        let p = parse_query("re100 zaku");
        assert_eq!(p.grade.as_deref(), Some("RE/100"));
        assert_eq!(p.tokens, ["zaku"]);
    }

    #[test]
    fn parse_fullwidth_hg_grade_only() {
        let p = parse_query("\u{ff28}\u{ff27}");
        assert_eq!(p.grade.as_deref(), Some("HG"));
        assert!(p.tokens.is_empty());
    }

    #[test]
    fn parse_hirm_token() {
        let p = parse_query("hirm wing");
        assert_eq!(p.grade.as_deref(), Some("HiRM"));
        assert_eq!(p.tokens, ["wing"]);
    }
}