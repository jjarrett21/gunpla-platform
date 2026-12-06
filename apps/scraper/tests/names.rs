use gunpla_scraper::names::{build_prompt, parse_names};
use std::collections::HashSet;

#[test]
fn parse_names_fenced_json() {
    let allowed: HashSet<i64> = [5545, 5019].into_iter().collect();
    let input = r#"```json
[{"id":5545,"name_en":"MG 1/100 Blaze Zaku Phantom (Heine Westenfluss Custom)"},{"id":5019,"name_en":"HG Keroro"}]
```"#;
    let parsed = parse_names(input, &allowed).unwrap();
    assert_eq!(parsed.len(), 2);
    assert_eq!(parsed[0].0, 5545);
    assert!(parsed[0].1.contains("Blaze Zaku"));
}

#[test]
fn parse_names_drops_ids_not_in_batch() {
    let allowed: HashSet<i64> = [5545].into_iter().collect();
    let input = r#"[{"id":5545,"name_en":"MG Zaku"},{"id":9999,"name_en":"Other Kit"}]"#;
    let parsed = parse_names(input, &allowed).unwrap();
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0].0, 5545);
}

#[test]
fn parse_names_drops_empty_name_en() {
    let allowed: HashSet<i64> = [1, 2, 3].into_iter().collect();
    let input = r#"[{"id":1,"name_en":"HG Zaku"},{"id":2,"name_en":""},{"id":3,"name_en":"   "}]"#;
    let parsed = parse_names(input, &allowed).unwrap();
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0].0, 1);
}

#[test]
fn build_prompt_lists_kits() {
    let items = vec![(5545, "MG 1/100 ブレイズザクファントム".to_string())];
    let prompt = build_prompt(&items);
    assert!(prompt.contains("5545"));
    assert!(prompt.contains("ブレイズザク"));
    assert!(prompt.contains("name_en"));
    assert!(prompt.contains("grade"));
}