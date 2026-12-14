use crate::automation::ValidationGate;

const GATE: &str = "### Validation Gate\n\n- No breaking change";

#[test]
fn inserts_gate_into_empty_body() -> Result<(), String> {
    assert_eq!(ValidationGate::replace("", GATE)?, GATE);

    Ok(())
}

#[test]
fn replaces_existing_gate() -> Result<(), String> {
    let body = "### Validation Gate\n\n- Breaking change";

    assert_eq!(ValidationGate::replace(body, GATE)?, GATE);

    Ok(())
}

#[test]
fn preserves_description_and_issue_outcomes() -> Result<(), String> {
    let body = "### Description\n\nContent\n\n### Validation Gate\n\nOld\n\n### Issue Outcomes\n\nCloses #1";

    let expected =
        format!("### Description\n\nContent\n\n{GATE}\n\n### Issue Outcomes\n\nCloses #1");

    assert_eq!(ValidationGate::replace(body, GATE)?, expected);

    Ok(())
}

#[test]
fn inserts_gate_before_issue_outcomes() -> Result<(), String> {
    let body = "### Description\n\nContent\n\n### Issue Outcomes\n\nCloses #1";

    let expected =
        format!("### Description\n\nContent\n\n{GATE}\n\n### Issue Outcomes\n\nCloses #1");

    assert_eq!(ValidationGate::replace(body, GATE)?, expected);

    Ok(())
}

#[test]
fn appends_gate_to_custom_description() -> Result<(), String> {
    let body = "Customer description";

    assert_eq!(
        ValidationGate::replace(body, GATE)?,
        format!("{body}\n\n{GATE}")
    );

    Ok(())
}

#[test]
fn preserves_existing_section_after_gate() -> Result<(), String> {
    let body = "### Validation Gate\n\nOld\n\n### Customer Notes\n\nKeep me";

    assert_eq!(
        ValidationGate::replace(body, GATE)?,
        format!("{GATE}\n\n### Customer Notes\n\nKeep me")
    );

    Ok(())
}

#[test]
fn preserves_higher_level_sections() -> Result<(), String> {
    let body = "### Validation Gate\n\nOld\n\n## Review\n\nKeep me";

    assert_eq!(
        ValidationGate::replace(body, GATE)?,
        format!("{GATE}\n\n## Review\n\nKeep me")
    );

    Ok(())
}

#[test]
fn replaces_nested_validation_content() -> Result<(), String> {
    let body = "### Validation Gate\n\n#### Previous details\n\nOld\n\n### Key Changes\n\nKeep";

    assert_eq!(
        ValidationGate::replace(body, GATE)?,
        format!("{GATE}\n\n### Key Changes\n\nKeep")
    );

    Ok(())
}

#[test]
fn is_idempotent() -> Result<(), String> {
    let body = "### Description\n\nExample\n\n### Issue Outcomes\n\nCloses #1";

    let first = ValidationGate::replace(body, GATE)?;
    let second = ValidationGate::replace(&first, GATE)?;

    assert_eq!(first, second);

    Ok(())
}

#[test]
fn rejects_duplicate_validation_sections() {
    let body = "### Validation Gate\n\nFirst\n\n### Validation Gate\n\nSecond";

    assert!(ValidationGate::replace(body, GATE).is_err());
}

#[test]
fn ignores_validation_heading_inside_code_fence() -> Result<(), String> {
    let body = "```markdown\n### Validation Gate\n\nExample\n```\n\n### Issue Outcomes";

    let expected =
        format!("```markdown\n### Validation Gate\n\nExample\n```\n\n{GATE}\n\n### Issue Outcomes");

    assert_eq!(ValidationGate::replace(body, GATE)?, expected);

    Ok(())
}

#[test]
fn ignores_headings_inside_tilde_fences() -> Result<(), String> {
    let body = "~~~markdown\n### Validation Gate\n~~~";

    assert_eq!(
        ValidationGate::replace(body, GATE)?,
        format!("{body}\n\n{GATE}")
    );

    Ok(())
}

#[test]
fn rejects_unclosed_code_fences() {
    let body = "```markdown\n### Validation Gate";

    assert!(ValidationGate::replace(body, GATE).is_err());
}

#[test]
fn preserves_windows_line_endings() -> Result<(), String> {
    let body = "### Validation Gate\r\n\r\nOld\r\n\r\n### Key Changes\r\n\r\nKeep";

    let expected =
        "### Validation Gate\r\n\r\n- No breaking change\r\n\r\n### Key Changes\r\n\r\nKeep";

    assert_eq!(ValidationGate::replace(body, GATE)?, expected);

    Ok(())
}

#[test]
fn preserves_trailing_newline() -> Result<(), String> {
    let body = "### Validation Gate\n\nOld\n";

    assert_eq!(ValidationGate::replace(body, GATE)?, format!("{GATE}\n"));

    Ok(())
}

#[test]
fn rejects_invalid_replacement_heading() {
    assert!(ValidationGate::replace("", "### Invalid").is_err());
}
