#![forbid(unsafe_code)]
#![allow(clippy::missing_errors_doc, clippy::missing_panics_doc)]

use std::fmt::Write as _;

use perishables_core::{
    AuditClock, Bundle, Finding, Tier, check_currency, check_drift, check_freshness,
    check_provenance, check_supersession, recompute_tier, sha256_hex, sort_findings,
};
use perishables_semantic::{
    grade, read_atscale_definition, read_cube_definition, read_cube_yaml,
    read_databricks_definition, read_definition, read_looker_definition, read_lookml_definition,
    read_ossie_definition, read_ossie_yaml, read_snowflake_definition,
};
use wasm_bindgen::prelude::*;

const WINDOW_START: &str = "2026-06-01";
const WINDOW_END: &str = "2027-03-01";
const SAMPLE_CSV_DEFAULT: &str = "order_id,amount_cents\n1,12500\n2,7500\n";

fn json_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 2);
    out.push('"');
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn xml_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

fn map_epoch_x(epoch: i64, start: i64, end: i64) -> i64 {
    let x_left = 180i64;
    let width = 580i64;
    let span = (end - start).max(1);
    let clamped = epoch.clamp(start, end);
    x_left + (clamped - start).saturating_mul(width) / span
}

#[allow(clippy::too_many_lines)]
fn render_timeline_row(
    svg: &mut String,
    concept: &perishables_core::Concept,
    row_y: usize,
    clock: AuditClock,
    win_start: i64,
    win_end: i64,
    findings: &[Finding],
) {
    let report = recompute_tier(concept, &clock);
    let concept_findings: Vec<&Finding> = findings
        .iter()
        .filter(|f| f.concept_id == concept.id)
        .collect();
    let bar_color = if !concept_findings.is_empty() {
        "#f87171"
    } else if report.recomputed_tier == Tier::HumanReviewed {
        "#34d399"
    } else if report.recomputed_tier == Tier::MachineConfirmed {
        "#60a5fa"
    } else {
        "#f59e0b"
    };

    let _ = writeln!(
        svg,
        r##"<text x="16" y="{ty}" fill="#e6edf3" font-family="ui-monospace,monospace" font-size="11" font-weight="700">{id}</text>"##,
        ty = row_y + 18,
        id = xml_escape(&concept.id)
    );
    let _ = writeln!(
        svg,
        r#"<text x="16" y="{ty}" fill="{bar_color}" font-family="ui-monospace,monospace" font-size="10">tier={tier}</text>"#,
        ty = row_y + 34,
        tier = report.recomputed_tier.name()
    );
    let _ = writeln!(
        svg,
        r##"<rect x="180" y="{ry}" width="580" height="10" rx="5" fill="#21262d"/>"##,
        ry = row_y + 12
    );

    let start_x = concept
        .generated_at
        .map_or(180, |ts| map_epoch_x(ts, win_start, win_end));
    let end_x = concept
        .stale_after
        .map_or(760, |ts| map_epoch_x(ts, win_start, win_end));
    let span_w = (end_x - start_x).max(8);
    let _ = writeln!(
        svg,
        r#"<rect x="{start_x}" y="{ry}" width="{span_w}" height="10" rx="5" fill="{bar_color}" fill-opacity="0.75"/>"#,
        ry = row_y + 12
    );

    if let Some(ev) = concept.verified.iter().filter_map(|v| v.at).max() {
        let vx = map_epoch_x(ev, win_start, win_end);
        let _ = writeln!(
            svg,
            r##"<circle cx="{vx}" cy="{cy}" r="5" fill="#e6edf3" stroke="{bar_color}" stroke-width="2"/>"##,
            cy = row_y + 17
        );
    }
    if !concept_findings.is_empty() {
        let codes: Vec<&str> = concept_findings.iter().map(|f| f.code.label()).collect();
        let _ = writeln!(
            svg,
            r##"<text x="180" y="{fy}" fill="#f87171" font-family="ui-monospace,monospace" font-size="10">{}</text>"##,
            xml_escape(&codes.join(", ")),
            fy = row_y + 40
        );
    }
}

fn render_timeline_svg(bundle: &Bundle, clock: AuditClock, findings: &[Finding]) -> String {
    let win_start = AuditClock::parse(WINDOW_START)
        .expect("window start valid")
        .epoch_seconds;
    let win_end = AuditClock::parse(WINDOW_END)
        .expect("window end valid")
        .epoch_seconds;
    let cursor_x = map_epoch_x(clock.epoch_seconds, win_start, win_end);

    let row_h = 56usize;
    let height = 74 + bundle.concepts.len().max(1) * row_h;
    let mut svg = String::with_capacity(4096);
    let _ = writeln!(
        svg,
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 800 {height}" width="800" height="{height}">"#
    );
    let _ = writeln!(
        svg,
        r##"<rect x="0" y="0" width="800" height="{height}" rx="8" fill="#0d1117" stroke="#30363d"/>"##
    );
    let verdict_color = if findings.is_empty() {
        "#34d399"
    } else {
        "#f87171"
    };
    let verdict_label = if findings.is_empty() {
        "PASS (0 findings)"
    } else {
        "FAIL"
    };
    let _ = writeln!(
        svg,
        r##"<text x="16" y="24" fill="#e6edf3" font-family="ui-monospace,monospace" font-size="12" font-weight="700">AUDITCLOCK={}  VERDICT={verdict_label} ({} findings)</text>"##,
        clock.to_rfc3339(),
        findings.len()
    );
    let _ = writeln!(
        svg,
        r##"<text x="180" y="46" fill="#8b949e" font-family="ui-monospace,monospace" font-size="10">{WINDOW_START}</text><text x="705" y="46" fill="#8b949e" font-family="ui-monospace,monospace" font-size="10">{WINDOW_END}</text>"##
    );

    for (idx, concept) in bundle.concepts.iter().enumerate() {
        render_timeline_row(
            &mut svg,
            concept,
            58 + idx * row_h,
            clock,
            win_start,
            win_end,
            findings,
        );
    }

    let line_bottom = height.saturating_sub(14);
    let _ = writeln!(
        svg,
        r#"<line x1="{cursor_x}" y1="50" x2="{cursor_x}" y2="{line_bottom}" stroke="{verdict_color}" stroke-width="2" stroke-dasharray="4 3"/>"#
    );
    svg.push_str("</svg>");
    svg
}

#[wasm_bindgen]
#[must_use]
pub fn evaluate_bundle_at(as_of: &str, csv_body: &str, churn_md: &str) -> String {
    let Some(clock) = AuditClock::parse(as_of) else {
        return format!(
            r#"{{"ok":false,"error":{},"findings":[],"svg":""}}"#,
            json_escape(&format!("unparseable --as-of date '{as_of}'"))
        );
    };
    let expected_sha = sha256_hex(SAMPLE_CSV_DEFAULT.as_bytes());
    let index_md = "---\nokf_version: \"0.3\"\ntitle: Live Trust-Decay Bundle\n---\n";
    let revenue_md = format!(
        "---\nid: metrics/net_revenue\ntype: Metric\nstatus: stable\ngenerated:\n  at: \"2026-06-15T00:00:00Z\"\nstale_after: \"2026-12-01T00:00:00Z\"\nverified:\n  - by: \"human:reviewer\"\n    at: \"2026-06-20T00:00:00Z\"\nsources:\n  - id: orders\n    resource: ../sources/orders.csv\n    sha256: {expected_sha}\n---\n\nRevenue metric tracked by [orders.csv](../sources/orders.csv)[^orders].\n\n[^orders]: Canonical daily extract.\n"
    );
    let legacy_md = "---\nid: metrics/legacy_ltv\ntype: Metric\nstatus: deprecated\nsuperseded_by: revenue\ngenerated:\n  at: \"2026-06-05T00:00:00Z\"\nstale_after: \"2026-10-01T00:00:00Z\"\nverified:\n  - by: \"human:reviewer\"\n    at: \"2026-06-10T00:00:00Z\"\n---\n\nSuperseded by `concepts/revenue`.\n";

    let bundle = Bundle::from_entries(&[
        ("index.md", index_md.as_bytes()),
        ("sources/orders.csv", csv_body.as_bytes()),
        ("concepts/revenue.md", revenue_md.as_bytes()),
        ("concepts/churn.md", churn_md.as_bytes()),
        ("concepts/legacy_ltv.md", legacy_md.as_bytes()),
    ]);

    let mut findings = check_currency(&bundle, &clock);
    findings.extend(check_supersession(&bundle));
    findings.extend(check_freshness(&bundle, &clock));
    findings.extend(check_provenance(&bundle));
    findings.extend(check_drift(&bundle));
    sort_findings(&mut findings);

    let svg = render_timeline_svg(&bundle, clock, &findings);
    let findings_json: Vec<String> = findings
        .iter()
        .map(|f| {
            format!(
                r#"{{"code":{},"concept":{},"detail":{}}}"#,
                json_escape(f.code.label()),
                json_escape(&f.concept_id),
                json_escape(&f.detail)
            )
        })
        .collect();

    format!(
        r#"{{"ok":true,"as_of":{},"concepts":{},"finding_count":{},"findings":[{}],"svg":{}}}"#,
        json_escape(&clock.to_rfc3339()),
        bundle.concepts.len(),
        findings.len(),
        findings_json.join(","),
        json_escape(&svg)
    )
}

#[wasm_bindgen]
#[must_use]
pub fn grade_semantic_snippet(ecosystem: &str, source: &str) -> String {
    let parsed = match ecosystem.trim().to_ascii_lowercase().as_str() {
        "dbt" => read_definition(source),
        "ossie" if source.trim_start().starts_with('{') => read_ossie_definition(source),
        "ossie" => read_ossie_yaml(source),
        "snowflake" => read_snowflake_definition(source),
        "databricks" => read_databricks_definition(source),
        "cube" if source.trim_start().starts_with('{') => read_cube_definition(source),
        "cube" => read_cube_yaml(source),
        "lookml" => read_lookml_definition(source),
        "looker" => read_looker_definition(source),
        "atscale" => read_atscale_definition(source),
        other => Err(format!("unsupported ecosystem '{other}'")),
    };
    let def = match parsed {
        Ok(d) => d,
        Err(err) => {
            return format!(
                r#"{{"ok":false,"error":{},"findings":[]}}"#,
                json_escape(&err)
            );
        }
    };
    let findings = grade(&def);
    let findings_json: Vec<String> = findings
        .iter()
        .map(|f| {
            format!(
                r#"{{"code":{},"item":{},"detail":{}}}"#,
                json_escape(f.code.label()),
                json_escape(&f.item),
                json_escape(&f.detail)
            )
        })
        .collect();
    format!(
        r#"{{"ok":true,"measures":{},"dimensions":{},"metrics":{},"finding_count":{},"findings":[{}]}}"#,
        def.measures.len(),
        def.dimensions.len(),
        def.metrics.len(),
        findings.len(),
        findings_json.join(",")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHURN_DEFAULT: &str = "---\nid: metrics/churn\ntype: Metric\nstatus: stable\ngenerated:\n  at: \"2026-07-01T00:00:00Z\"\nstale_after: \"2027-01-15T00:00:00Z\"\nverified:\n  - by: \"human:analyst\"\n    at: \"2026-07-10T00:00:00Z\"\n---\n\nMonthly logo churn rate.\n";

    #[test]
    fn trust_decay_flips_clean_to_stale_to_drift() {
        let early = evaluate_bundle_at("2026-09-01", SAMPLE_CSV_DEFAULT, CHURN_DEFAULT);
        assert!(early.contains(r#""finding_count":0"#));

        let late = evaluate_bundle_at("2026-12-05", SAMPLE_CSV_DEFAULT, CHURN_DEFAULT);
        assert!(late.contains("STALE_BUT_STABLE"));

        let drifted = evaluate_bundle_at(
            "2026-09-01",
            "order_id,amount_cents\n1,99999\n",
            CHURN_DEFAULT,
        );
        assert!(drifted.contains("SOURCE_DRIFT"));
    }

    #[test]
    fn semantic_grader_catches_dangling_lookml() {
        let lookml = "view: orders { measure: total { type: sum sql: ${missing_field} ;; } }";
        let res = grade_semantic_snippet("lookml", lookml);
        assert!(res.contains(r#""ok":true"#));
        assert!(res.contains(r#""finding_count":1"#));
    }
}
