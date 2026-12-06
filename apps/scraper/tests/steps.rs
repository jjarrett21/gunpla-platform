use gunpla_scraper::steps::parse_detector_output;

#[test]
fn parse_detector_output_valid_two_items() {
    let json = r#"[
        {"step_no": 1, "x": 0.1, "y": 0.2, "w": 0.3, "h": 0.4, "confidence": 0.95},
        {"step_no": 2, "x": 0.5, "y": 0.6, "w": 0.1, "h": 0.1, "confidence": 0.8}
    ]"#;
    let steps = parse_detector_output(json, 5545, 3, "cv").unwrap();
    assert_eq!(steps.len(), 2);
    assert_eq!(steps[0].kit_id, 5545);
    assert_eq!(steps[0].page_no, 3);
    assert_eq!(steps[0].step_no, 1);
    assert_eq!(steps[0].model, "cv");
    assert_eq!(steps[1].step_no, 2);
}

#[test]
fn parse_detector_output_rejects_coord_out_of_range() {
    let json = r#"[{"step_no": 1, "x": 1.4, "y": 0.2, "w": 0.3, "h": 0.4, "confidence": 0.9}]"#;
    assert!(parse_detector_output(json, 1, 1, "cv").is_err());
}

#[test]
fn parse_detector_output_dedupes_by_confidence() {
    let json = r#"[
        {"step_no": 3, "x": 0.1, "y": 0.1, "w": 0.2, "h": 0.2, "confidence": 0.4},
        {"step_no": 3, "x": 0.15, "y": 0.15, "w": 0.2, "h": 0.2, "confidence": 0.9}
    ]"#;
    let steps = parse_detector_output(json, 1, 1, "cv").unwrap();
    assert_eq!(steps.len(), 1);
    assert!((steps[0].confidence - 0.9).abs() < f64::EPSILON);
}

#[test]
fn parse_detector_output_empty() {
    let steps = parse_detector_output("[]", 1, 1, "cv").unwrap();
    assert!(steps.is_empty());
}