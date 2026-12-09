use gunpla_scraper::steps::{parse_detector_output, sequence_pages, RawStep};

#[test]
fn parse_detector_output_valid_two_items() {
    let json = r#"[
        {"step_no": 1, "x": 0.1, "y": 0.2, "w": 0.3, "h": 0.4, "confidence": 0.95, "printed": true, "source": "cv"},
        {"step_no": 2, "x": 0.5, "y": 0.6, "w": 0.1, "h": 0.1, "confidence": 0.8, "printed": true, "source": "cv"}
    ]"#;
    let raw = parse_detector_output(json).unwrap();
    assert_eq!(raw.len(), 2);
    let steps = sequence_pages(5545, &[(3, raw)]);
    assert_eq!(steps.len(), 2);
    assert_eq!(steps[0].kit_id, 5545);
    assert_eq!(steps[0].page_no, 3);
    assert_eq!(steps[0].step_no, 1);
    assert_eq!(steps[0].model, "cv");
    assert_eq!(steps[1].step_no, 2);
}

#[test]
fn parse_detector_output_rejects_coord_out_of_range() {
    let json = r#"[{"step_no": 1, "x": 1.4, "y": 0.2, "w": 0.3, "h": 0.4, "confidence": 0.9, "printed": true, "source": "cv"}]"#;
    assert!(parse_detector_output(json).is_err());
}

#[test]
fn parse_detector_output_keeps_duplicate_step_nos() {
    let json = r#"[
        {"step_no": 3, "x": 0.1, "y": 0.1, "w": 0.2, "h": 0.2, "confidence": 0.4, "printed": true, "source": "cv"},
        {"step_no": 3, "x": 0.15, "y": 0.15, "w": 0.2, "h": 0.2, "confidence": 0.9, "printed": true, "source": "cv"}
    ]"#;
    let raw = parse_detector_output(json).unwrap();
    assert_eq!(raw.len(), 2);
    let steps = sequence_pages(1, &[(1, raw)]);
    assert_eq!(steps.len(), 2);
    assert_eq!(steps[0].seq, 0);
    assert_eq!(steps[0].part, 0);
    assert_eq!(steps[1].seq, 0);
    assert_eq!(steps[1].part, 1);
}

#[test]
fn parse_detector_output_empty() {
    let raw = parse_detector_output("[]").unwrap();
    assert!(raw.is_empty());
}

#[test]
fn parse_detector_output_defaults_printed_for_claude_shape() {
    let json = r#"[{"step_no": 1, "x": 0.1, "y": 0.2, "w": 0.3, "h": 0.4, "confidence": 0.95}]"#;
    let raw: Vec<RawStep> = parse_detector_output(json).unwrap();
    assert!(raw[0].printed);
    let steps = sequence_pages(1, &[(1, raw)]);
    assert_eq!(steps.len(), 1);
    assert_eq!(steps[0].part, 0);
}