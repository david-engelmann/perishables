#![forbid(unsafe_code)]
#![allow(clippy::missing_errors_doc, clippy::missing_panics_doc)]

use std::fmt::Write as _;

use perishables_core::{
    AuditClock, Bundle, Finding, Tier, check_currency, check_drift, check_freshness,
    check_provenance, check_supersession, info_notes, recompute_tier, sha256_hex, sort_findings,
};
use perishables_semantic::{
    Code, Definition, Json, Note, OsiCode, OsiFinding, OsiModel, audit_osi, grade, notes,
    osi_notes, parse_json, read_atscale_definition, read_cube_definition, read_cube_yaml,
    read_databricks_definition, read_definition, read_looker_definition, read_lookml_definition,
    read_lookml_project, read_osi_model, read_osi_yaml, read_ossie_definition, read_ossie_yaml,
    read_snowflake_definition,
};
use wasm_bindgen::prelude::*;

const WINDOW_START: &str = "2026-04-01";
const WINDOW_END: &str = "2027-03-01";
const CLEAN_ORDERS_CSV: &str = "order_id,amount_cents\n1,12500\n2,7500\n";
const CLEAN_ORDERS_HASH: &str = "7eb90b957db7684c07a525598cfa8d8c5f16452bf90d578be7771948aa1ad14d";
#[cfg(test)]
const CLEAN_LEDGER_CSV: &str = "txn_id,region,amount_usd\ntxn_101,US,48200\ntxn_102,EU,31800\n";
const CLEAN_LEDGER_HASH: &str = "161170b9119e607431922920394a1a340f32dac18c64c6f0dad53bb11dd8fafc";

#[derive(Clone)]
struct VirtualFile {
    path: String,
    content: String,
}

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

fn json_files_array(files: &[(&str, &str)]) -> String {
    let parts: Vec<String> = files
        .iter()
        .map(|(path, content)| {
            format!(
                r#"{{"path":{},"content":{}}}"#,
                json_escape(path),
                json_escape(content)
            )
        })
        .collect();
    format!("[{}]", parts.join(","))
}

fn parse_virtual_files(files_json: &str) -> Result<Vec<VirtualFile>, String> {
    let root = parse_json(files_json).map_err(|e| format!("invalid virtual files JSON: {e}"))?;
    let list = root
        .as_list()
        .ok_or_else(|| "virtual files payload must be a JSON array".to_string())?;
    let mut out = Vec::with_capacity(list.len());
    for entry in list {
        let Some(path) = entry.get("path").and_then(Json::as_str) else {
            return Err("each virtual file entry requires string 'path'".to_string());
        };
        let Some(content) = entry.get("content").and_then(Json::as_str) else {
            return Err(format!("virtual file '{path}' is missing string 'content'"));
        };
        out.push(VirtualFile {
            path: path.to_string(),
            content: content.to_string(),
        });
    }
    Ok(out)
}

fn preset_revenue_md() -> String {
    format!(
        "---\nid: metrics/revenue\ntype: Metric\nstatus: stable\ngenerated:\n  at: \"2026-11-05T00:00:00Z\"\nstale_after: \"2027-01-15T00:00:00Z\"\nverified:\n  - by: \"human:cfo\"\n    at: \"2026-08-10T00:00:00Z\"\nsources:\n  - id: orders\n    resource: /data/orders.csv\n    sha256: {CLEAN_ORDERS_HASH}\n---\n\nNet settled order revenue across all channels[^orders].\n\n[^orders]: [Settled orders extract](/data/orders.csv)\n"
    )
}

fn preset_arr_md() -> &'static str {
    "---\nid: metrics/arr\ntype: Metric\nstatus: stable\ngenerated:\n  at: \"2026-06-01T00:00:00Z\"\nstale_after: \"2026-11-01T00:00:00Z\"\nverified:\n  - by: \"human:revops\"\n    at: \"2026-06-10T00:00:00Z\"\n---\n\nAnnualized recurring revenue before FX adjustments.\n"
}

fn preset_legacy_arr_md() -> &'static str {
    "---\nid: metrics/legacy_arr\ntype: Metric\nstatus: deprecated\nsuperseded_by: /metrics/revenue.md\ngenerated:\n  at: \"2026-05-01T00:00:00Z\"\nverified:\n  - by: \"human:revops\"\n    at: \"2026-05-05T00:00:00Z\"\n---\n\nRetired pre-2026 ARR rollup. Use metrics/revenue instead.\n"
}

fn preset_drift_gmv_md() -> String {
    format!(
        "---\nid: metrics/gmv\ntype: Metric\nstatus: stable\ngenerated:\n  at: \"2026-09-01T00:00:00Z\"\nstale_after: \"2027-02-01T00:00:00Z\"\nverified:\n  - by: \"human:analytics-lead\"\n    at: \"2026-09-02T00:00:00Z\"\nsources:\n  - id: ledger\n    resource: /data/ledger.csv\n    sha256: {CLEAN_LEDGER_HASH}\n---\n\nGross merchandise volume backed by the clean settled extract[^ledger].\n\n[^ledger]: [Settled ledger extract](/data/ledger.csv)\n"
    )
}

fn lookml_orders_sample() -> &'static str {
    "view: orders {\n  dimension: id { type: number sql: ${TABLE}.id ;; }\n  dimension_group: created {\n    type: time\n    timeframes: [raw, date, month]\n    sql: ${TABLE}.created_at ;;\n  }\n  measure: total_revenue {\n    type: sum\n    sql: ${TABLE}.amount ;;\n  }\n  measure: net_ratio {\n    type: number\n    sql: ${total_revenue} / ${created_month} ;;\n  }\n  measure: cross_leak {\n    type: number\n    sql: ${email} ;;\n  }\n}\n"
}

fn lookml_customers_sample() -> &'static str {
    "view: customers {\n  dimension: id { type: number sql: ${TABLE}.id ;; }\n  dimension: email { type: string sql: ${TABLE}.email ;; }\n}\n"
}

fn lookml_model_sample() -> &'static str {
    "explore: orders {\n  join: billing_customer {\n    from: customers\n    relationship: many_to_one\n    sql_on: ${orders.id} = ${billing_customer.id} ;;\n  }\n}\n"
}

fn snowflake_sample() -> &'static str {
    "name: sales_view\ndescription: Sales semantic view whose verification predates its last edit.\ntables:\n  - name: orders\n    table: SALES_DB.PUBLIC.ORDERS\n    facts:\n      - name: revenue\n        expr: AMOUNT\n  - name: customers\n    table: SALES_DB.PUBLIC.CUSTOMERS\n    dimensions:\n      - name: region\n        expr: REGION\nrelationships:\n  - name: orders_to_customers\n    left_table: orders\n    right_table: customers\n  - name: orders_to_missing\n    left_table: orders\n    right_table: shipments\nverified_queries:\n  - name: total_revenue_check\n    question: What is total revenue?\n    sql: SELECT SUM(AMOUNT) FROM ORDERS\n    verified_by: a.analyst\n    verified_at: 1760000000\n"
}

fn osi_sample() -> &'static str {
    "version: 0.3.0.dev0\nname: retail_osi\ndatasets:\n  - name: orders\n    source: prod.orders\n    primary_key:\n      - order_id\n      - missing_key\n    fields:\n      - name: order_id\n        expression:\n          sql: o_orderkey\n      - name: amount\n        expression:\n          sql: o_totalprice\n    metrics:\n      - name: amount\n        expression:\n          sql: SUM(source.o_totalprice)\nmetrics:\n  - name: broken_model_metric\n    expression:\n      sql: SUM(amount)\n"
}

fn dbt_map_sample() -> &'static str {
    "{\n  \"semantic_models\": {\n    \"semantic_model.shop.orders\": {\n      \"name\": \"orders\",\n      \"measures\": [{\"name\": \"revenue\"}, {\"name\": \"order_count\"}],\n      \"dimensions\": [{\"name\": \"order_date\"}],\n      \"entities\": [{\"name\": \"order_id\", \"type\": \"primary\"}]\n    }\n  },\n  \"metrics\": {\n    \"metric.shop.aov_broken\": {\n      \"name\": \"aov_broken\",\n      \"type\": \"ratio\",\n      \"type_params\": {\n        \"numerator\": {\"name\": \"revenue\"},\n        \"denominator\": {\"name\": \"missing_count\"}\n      }\n    }\n  }\n}\n"
}

fn ossie_sample() -> &'static str {
    "version: 0.3.0.dev0\nname: ossie_sales\ndatasets:\n  - name: orders\n    source: prod.orders\n    fields:\n      - name: revenue\n        ai_context:\n          synonyms: [\"gross sales\"]\n      - name: total\n        ai_context:\n          synonyms: [\"gross sales\"]\nrelationships:\n  - name: orders_to_missing\n    from: orders\n    to: shipments\n"
}

fn cube_sample() -> &'static str {
    "cubes:\n  - name: orders\n    measures:\n      - name: revenue\n    dimensions:\n      - name: id\n    joins:\n      - name: shipments\n        relationship: one_to_many\n        sql: \"{CUBE}.id = {shipments}.order_id\"\n"
}

fn databricks_sample() -> &'static str {
    "{\n  \"version\": 2,\n  \"data_sources\": {\n    \"tables\": [{\n      \"identifier\": \"sales.public.orders\",\n      \"column_configs\": [{\"name\": \"amount\"}]\n    }]\n  },\n  \"benchmarks\": {\n    \"questions\": [{\n      \"id\": \"bench_aov\",\n      \"question\": [\"What is average order value?\"],\n      \"answer\": []\n    }]\n  }\n}\n"
}

fn atscale_sample() -> &'static str {
    "{\n  \"name\": \"sales_model\",\n  \"dimensions\": [{\n    \"unique_name\": \"orders\",\n    \"attributes\": [{\"unique_name\": \"region\", \"caption\": \"Region\"}]\n  }],\n  \"hierarchies\": [{\n    \"unique_name\": \"geography\",\n    \"dimension\": \"orders\",\n    \"levels\": [{\"attribute\": \"region\"}, {\"attribute\": \"country\"}]\n  }],\n  \"measures\": [{\"unique_name\": \"revenue\", \"caption\": \"Revenue\"}]\n}\n"
}

fn looker_sample() -> &'static str {
    "{\n  \"explores\": [{\n    \"name\": \"orders\",\n    \"view_name\": \"orders\",\n    \"joins\": [{\"name\": \"shipments\", \"relationship\": \"one_to_many\"}]\n  }],\n  \"views\": [{\n    \"name\": \"orders\",\n    \"dimensions\": [{\"name\": \"region\", \"synonyms\": [\"revenue\"]}],\n    \"measures\": [{\"name\": \"total_revenue\"}]\n  }]\n}\n"
}

#[wasm_bindgen]
#[must_use]
pub fn get_ecosystem_sample(ecosystem: &str) -> String {
    match ecosystem.trim().to_ascii_lowercase().as_str() {
        "lookml" => json_files_array(&[
            ("orders.view.lkml", lookml_orders_sample()),
            ("customers.view.lkml", lookml_customers_sample()),
            ("sales.model.lkml", lookml_model_sample()),
        ]),
        "snowflake" => json_files_array(&[("sales_view.yaml", snowflake_sample())]),
        "osi" => json_files_array(&[("retail.osi.yaml", osi_sample())]),
        "ossie" => json_files_array(&[("ossie_sales.yaml", ossie_sample())]),
        "cube" => json_files_array(&[("orders.yaml", cube_sample())]),
        "databricks" => json_files_array(&[("genie_space.json", databricks_sample())]),
        "atscale" => json_files_array(&[("sales_model.json", atscale_sample())]),
        "looker" => json_files_array(&[("looker_api.json", looker_sample())]),
        _ => json_files_array(&[("target/manifest.json", dbt_map_sample())]),
    }
}

#[wasm_bindgen]
#[must_use]
pub fn get_presets_json() -> String {
    let rev = preset_revenue_md();
    let drift_gmv = preset_drift_gmv_md();
    let tampered_ledger = "txn_id,region,amount_usd\ntxn_101,US,48201\ntxn_102,EU,31800\n";

    let p1 = format!(
        r#"{{"id":"silent-tier-drop","title":"Silent Tier Drop (OKF)","badge":"OKF Trust","mode":"okf","ecosystem":"okf","as_of":"2026-11-20","changed_at":"","linter_status":"Markdown & YAML frontmatter: PASS (valid YAML syntax)","summary":"Metric markdown was edited Nov 5, but its stale frontmatter still claims CFO verification from Aug 10. perishables recomputes the tier down to unverified and catches ARR aging past stale_after.","files":{}}}"#,
        json_files_array(&[
            ("metrics/revenue.md", &rev),
            ("metrics/arr.md", preset_arr_md()),
            ("metrics/legacy_arr.md", preset_legacy_arr_md()),
            ("data/orders.csv", CLEAN_ORDERS_CSV),
        ])
    );

    let p2 = format!(
        r#"{{"id":"source-drift","title":"Source Extract Drift (SHA-256)","badge":"SHA-256","mode":"okf","ecosystem":"okf","as_of":"2026-10-01","changed_at":"","linter_status":"Markdown & CSV linters: PASS (well-formed CSV & YAML)","summary":"One cell in data/ledger.csv changed (48200 -> 48201). The SHA-256 provenance gate catches SOURCE_DRIFT immediately with exact expected vs actual digest.","files":{}}}"#,
        json_files_array(&[
            ("metrics/gmv.md", &drift_gmv),
            ("data/ledger.csv", tampered_ledger),
        ])
    );

    let p3 = format!(
        r#"{{"id":"lookml-project","title":"Multi-File LookML & Derived Refs","badge":"LookML","mode":"semantic","ecosystem":"lookml","as_of":"2026-11-20","changed_at":"","linter_status":"YAML/LookML syntax check: PASS","summary":"Grades across orders.view.lkml, customers.view.lkml, and sales.model.lkml. Allows derived ${{total_revenue}}, timeframes, Liquid SQL, and join aliases while pinning the cross-view ${{email}} leak to orders.view.lkml with exact line locations.","files":{}}}"#,
        json_files_array(&[
            ("orders.view.lkml", lookml_orders_sample()),
            ("customers.view.lkml", lookml_customers_sample()),
            ("sales.model.lkml", lookml_model_sample()),
        ])
    );

    let p4 = format!(
        r#"{{"id":"snowflake-decay","title":"Snowflake Verified Query Decay","badge":"Snowflake","mode":"semantic","ecosystem":"snowflake","as_of":"2026-11-20","changed_at":"2026-11-20","linter_status":"Snowflake YAML schema check: PASS","summary":"SYSTEM$READ_YAML_FROM_SEMANTIC_VIEW validates structurally, yet verified_at predates --changed-at (LAPSED_VERIFIED_QUERY) and a join targets missing table shipments (DANGLING_RELATIONSHIP).","files":{}}}"#,
        json_files_array(&[("sales_view.yaml", snowflake_sample())])
    );

    let p5 = format!(
        r#"{{"id":"osi-audit","title":"Apache OSI v0.3 Spec Audit","badge":"OSI","mode":"semantic","ecosystem":"osi","as_of":"2026-11-20","changed_at":"","linter_status":"YAML parser: PASS","summary":"Enforces Apache OSI 0.3.0.dev0 rules: catches unqualified field access inside a model-scoped metric (METRIC_SCOPE_VIOLATION), field/metric name collision, and missing key fields.","files":{}}}"#,
        json_files_array(&[("retail.osi.yaml", osi_sample())])
    );

    let p6 = format!(
        r#"{{"id":"dbt-map-manifest","title":"dbt manifest.json Map & Ratio","badge":"dbt","mode":"semantic","ecosystem":"dbt","as_of":"2026-11-20","changed_at":"","linter_status":"JSON schema parser: PASS","summary":"Reads map-keyed target/manifest.json objects natively (not just semantic_manifest.json arrays) and catches dangling ratio denominator ref missing_count.","files":{}}}"#,
        json_files_array(&[("target/manifest.json", dbt_map_sample())])
    );

    format!("[{p1},{p2},{p3},{p4},{p5},{p6}]")
}

fn map_epoch_x(epoch: i64, start: i64, end: i64) -> i64 {
    let x_left = 195i64;
    let width = 565i64;
    let span = (end - start).max(1);
    let clamped = epoch.clamp(start, end);
    x_left + (clamped - start).saturating_mul(width) / span
}

fn okf_tier_color(findings_for_concept: usize, tier: Tier) -> &'static str {
    if findings_for_concept > 0 {
        "#f87171"
    } else if tier == Tier::HumanReviewed {
        "#34d399"
    } else if tier == Tier::MachineConfirmed {
        "#60a5fa"
    } else {
        "#f59e0b"
    }
}

fn render_okf_timeline_row(
    svg: &mut String,
    concept: &perishables_core::Concept,
    row_y: usize,
    clock: AuditClock,
    win_start: i64,
    win_end: i64,
    findings: &[Finding],
) {
    let report = recompute_tier(concept, &clock);
    let cf: Vec<&Finding> = findings
        .iter()
        .filter(|f| f.concept_id == concept.id)
        .collect();
    let color = okf_tier_color(cf.len(), report.recomputed_tier);
    let drop_note = if report.raw_tier == report.recomputed_tier {
        report.recomputed_tier.name().to_string()
    } else {
        format!(
            "{} -> {}",
            report.raw_tier.name(),
            report.recomputed_tier.name()
        )
    };
    let _ = writeln!(
        svg,
        r##"<text x="16" y="{ty}" fill="#e6edf3" font-family="ui-monospace,monospace" font-size="11" font-weight="700">{id}</text>"##,
        ty = row_y + 18,
        id = xml_escape(&concept.id)
    );
    let _ = writeln!(
        svg,
        r#"<text x="16" y="{ty}" fill="{color}" font-family="ui-monospace,monospace" font-size="10">{drop}</text>"#,
        ty = row_y + 34,
        drop = xml_escape(&drop_note)
    );
    let _ = writeln!(
        svg,
        r##"<rect x="195" y="{ry}" width="565" height="10" rx="5" fill="#21262d"/>"##,
        ry = row_y + 11
    );
    let start_x = concept
        .generated_at
        .map_or(195, |ts| map_epoch_x(ts, win_start, win_end));
    let end_x = concept
        .stale_after
        .map_or(760, |ts| map_epoch_x(ts, win_start, win_end));
    let span_w = (end_x - start_x).max(8);
    let _ = writeln!(
        svg,
        r#"<rect x="{start_x}" y="{ry}" width="{span_w}" height="10" rx="5" fill="{color}" fill-opacity="0.75"/>"#,
        ry = row_y + 11
    );
    if let Some(ev) = concept.verified.iter().filter_map(|v| v.at).max() {
        let vx = map_epoch_x(ev, win_start, win_end);
        let _ = writeln!(
            svg,
            r##"<circle cx="{vx}" cy="{cy}" r="5" fill="#e6edf3" stroke="{color}" stroke-width="2"/>"##,
            cy = row_y + 16
        );
    }
    if let Some(target) = &concept.superseded_by {
        let _ = writeln!(
            svg,
            r##"<text x="195" y="{sy}" fill="#d2a8ff" font-family="ui-monospace,monospace" font-size="10">superseded_by -&gt; {target}</text>"##,
            sy = row_y + 34,
            target = xml_escape(target)
        );
    }
    if !cf.is_empty() {
        let codes: Vec<&str> = cf.iter().map(|f| f.code.label()).collect();
        let _ = writeln!(
            svg,
            r##"<text x="195" y="{fy}" fill="#f87171" font-family="ui-monospace,monospace" font-size="10" font-weight="700">{codes}</text>"##,
            codes = xml_escape(&codes.join(", ")),
            fy = row_y + 49
        );
    }
}

fn render_okf_timeline_svg(bundle: &Bundle, clock: AuditClock, findings: &[Finding]) -> String {
    let win_start = AuditClock::parse(WINDOW_START)
        .expect("window start")
        .epoch_seconds;
    let win_end = AuditClock::parse(WINDOW_END)
        .expect("window end")
        .epoch_seconds;
    let cursor_x = map_epoch_x(clock.epoch_seconds, win_start, win_end);
    let row_h = 62usize;
    let height = 84 + bundle.concepts.len().max(1) * row_h;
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
        "PASS (exit 0)"
    } else {
        "FAIL (exit 1)"
    };
    let _ = writeln!(
        svg,
        r##"<text x="16" y="24" fill="#e6edf3" font-family="ui-monospace,monospace" font-size="12" font-weight="700">AUDITCLOCK={}   VERDICT={verdict_label} ({} {})</text>"##,
        clock.to_rfc3339(),
        findings.len(),
        finding_word(findings.len())
    );
    let _ = writeln!(
        svg,
        r##"<text x="195" y="46" fill="#8b949e" font-family="ui-monospace,monospace" font-size="10">{WINDOW_START}</text><text x="448" y="46" text-anchor="middle" fill="#8b949e" font-family="ui-monospace,monospace" font-size="10">dot = verified.at | bar = generated..stale_after</text><text x="702" y="46" fill="#8b949e" font-family="ui-monospace,monospace" font-size="10">{WINDOW_END}</text>"##
    );

    for (idx, concept) in bundle.concepts.iter().enumerate() {
        render_okf_timeline_row(
            &mut svg,
            concept,
            60 + idx * row_h,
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

const fn finding_word(n: usize) -> &'static str {
    if n == 1 { "finding" } else { "findings" }
}

struct GraphNode {
    name: String,
    subtitle: String,
    has_err: bool,
}

struct GraphEdge {
    from: String,
    to: String,
    label: String,
    dangling: bool,
}

fn render_entity_graph_svg(title: &str, nodes: &[GraphNode], edges: &[GraphEdge]) -> String {
    let cols = 3usize;
    let shown = nodes.len().max(1);
    let rows = shown.div_ceil(cols);
    let height = 70 + rows * 88 + edges.len() * 20;
    let mut svg = String::with_capacity(4096);
    let _ = writeln!(
        svg,
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 800 {height}" width="800" height="{height}">"#
    );
    let _ = writeln!(
        svg,
        r##"<rect x="0" y="0" width="800" height="{height}" rx="8" fill="#0d1117" stroke="#30363d"/>"##
    );
    let _ = writeln!(
        svg,
        r##"<text x="16" y="24" fill="#e6edf3" font-family="ui-monospace,monospace" font-size="12" font-weight="700">{}</text>"##,
        xml_escape(title)
    );
    if nodes.is_empty() {
        let _ = writeln!(
            svg,
            r##"<text x="16" y="54" fill="#8b949e" font-family="ui-monospace,monospace" font-size="11">No named tables/models parsed for graph view.</text></svg>"##
        );
        return svg;
    }

    for (idx, node) in nodes.iter().enumerate() {
        let col = idx % cols;
        let row = idx / cols;
        let x = 16 + col * 258;
        let y = 44 + row * 84;
        let stroke = if node.has_err { "#f87171" } else { "#34d399" };
        let _ = writeln!(
            svg,
            r##"<rect x="{x}" y="{y}" width="242" height="66" rx="6" fill="#161b22" stroke="{stroke}" stroke-width="1.5"/>"##
        );
        let _ = writeln!(
            svg,
            r##"<text x="{tx}" y="{ty}" fill="#e6edf3" font-family="ui-monospace,monospace" font-size="12" font-weight="700">{}</text>"##,
            xml_escape(&node.name),
            tx = x + 12,
            ty = y + 24
        );
        let _ = writeln!(
            svg,
            r##"<text x="{tx}" y="{ty}" fill="#b1bac4" font-family="ui-monospace,monospace" font-size="10">{}</text>"##,
            xml_escape(&node.subtitle),
            tx = x + 12,
            ty = y + 46
        );
    }

    let edge_start_y = 56 + rows * 84;
    for (idx, edge) in edges.iter().enumerate() {
        let y = edge_start_y + idx * 20;
        let color = if edge.dangling { "#f87171" } else { "#58a6ff" };
        let tag = if edge.dangling { "DANGLING" } else { "JOIN OK" };
        let _ = writeln!(
            svg,
            r#"<text x="16" y="{y}" fill="{color}" font-family="ui-monospace,monospace" font-size="11">[{tag}] {from} --&gt; {to} ({label})</text>"#,
            from = xml_escape(&edge.from),
            to = xml_escape(&edge.to),
            label = xml_escape(&edge.label)
        );
    }
    svg.push_str("</svg>");
    svg
}

struct OutputItem<'a> {
    rule: &'a str,
    file: &'a str,
    line: Option<u32>,
    detail: &'a str,
}

fn format_outputs_json(tool_cmd: &str, items: &[OutputItem<'_>], notes_list: &[String]) -> String {
    let mut human = String::new();
    if items.is_empty() {
        let _ = writeln!(human, "PASS: 0 findings ({tool_cmd})");
    } else {
        let _ = writeln!(
            human,
            "FAIL: {} {} ({tool_cmd})",
            items.len(),
            finding_word(items.len())
        );
        for item in items {
            let loc = match item.line {
                Some(l) => format!("{}:{l}", item.file),
                None => item.file.to_string(),
            };
            let _ = writeln!(human, "  [{}] {} - {}", item.rule, loc, item.detail);
        }
    }
    for n in notes_list {
        let _ = writeln!(human, "  note: {n}");
    }

    let mut github = String::new();
    for item in items {
        if let Some(line) = item.line {
            let _ = writeln!(
                github,
                "::error file={},line={line},title={}::{}",
                item.file, item.rule, item.detail
            );
        } else {
            let _ = writeln!(
                github,
                "::error file={},title={}::{}",
                item.file, item.rule, item.detail
            );
        }
    }
    if github.is_empty() {
        github.push_str("::notice ::0 findings\n");
    }

    let sarif_results: Vec<String> = items
        .iter()
        .map(|item| {
            let region = item
                .line
                .map_or_else(String::new, |l| format!(r#","region":{{"startLine":{l}}}"#));
            format!(
                r#"{{"ruleId":{},"level":"error","message":{{"text":{}}},"locations":[{{"physicalLocation":{{"artifactLocation":{{"uri":{}}}{region}}}}}]}}"#,
                json_escape(item.rule),
                json_escape(item.detail),
                json_escape(item.file)
            )
        })
        .collect();
    let sarif = format!(
        r#"{{"version":"2.1.0","$schema":"https://json.schemastore.org/sarif-2.1.0.json","runs":[{{"tool":{{"driver":{{"name":"perishables","version":"0.4.0"}}}},"results":[{}]}}]}}"#,
        sarif_results.join(",")
    );

    format!(
        r#"{{"human":{},"github":{},"sarif":{}}}"#,
        json_escape(human.trim_end()),
        json_escape(github.trim_end()),
        json_escape(&sarif)
    )
}

#[allow(clippy::too_many_lines)]
#[wasm_bindgen]
#[must_use]
pub fn evaluate_okf_playground(as_of: &str, files_json: &str) -> String {
    let Some(clock) = AuditClock::parse(as_of.trim()) else {
        return format!(
            r#"{{"ok":false,"error":{},"findings":[]}}"#,
            json_escape("invalid --as-of date; expected YYYY-MM-DD or RFC 3339")
        );
    };
    let files = match parse_virtual_files(files_json) {
        Ok(f) => f,
        Err(err) => {
            return format!(
                r#"{{"ok":false,"error":{},"findings":[]}}"#,
                json_escape(&err)
            );
        }
    };
    let entries: Vec<(&str, &[u8])> = files
        .iter()
        .map(|f| (f.path.as_str(), f.content.as_bytes()))
        .collect();
    let bundle = Bundle::from_entries(&entries);

    let mut findings = Vec::new();
    findings.extend(check_currency(&bundle, &clock));
    findings.extend(check_freshness(&bundle, &clock));
    findings.extend(check_supersession(&bundle));
    findings.extend(check_provenance(&bundle));
    findings.extend(check_drift(&bundle));
    sort_findings(&mut findings);

    let note_strings: Vec<String> = info_notes(&bundle, &clock)
        .into_iter()
        .map(|n| format!("{}: {}", n.concept_id, n.text))
        .collect();

    let svg = render_okf_timeline_svg(&bundle, clock, &findings);
    let concept_files: Vec<String> = bundle
        .concepts
        .iter()
        .map(|c| format!("{}.md", c.id))
        .collect();
    let output_items: Vec<OutputItem<'_>> = findings
        .iter()
        .enumerate()
        .map(|(idx, f)| OutputItem {
            rule: f.code.label(),
            file: concept_files
                .iter()
                .find(|p| p.strip_suffix(".md") == Some(f.concept_id.as_str()))
                .map_or(f.concept_id.as_str(), String::as_str),
            line: Some(u32::try_from(idx + 1).unwrap_or(1)),
            detail: &f.detail,
        })
        .collect();
    let outputs_json = format_outputs_json("perishables audit", &output_items, &note_strings);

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

    let tiers_json: Vec<String> = bundle
        .concepts
        .iter()
        .map(|c| {
            let r = recompute_tier(c, &clock);
            format!(
                r#"{{"id":{},"raw":{},"recomputed":{}}}"#,
                json_escape(&c.id),
                json_escape(r.raw_tier.name()),
                json_escape(r.recomputed_tier.name())
            )
        })
        .collect();

    let hashes_json: Vec<String> = files
        .iter()
        .filter(|f| {
            !std::path::Path::new(&f.path)
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("md"))
        })
        .map(|f| {
            format!(
                r#"{{"path":{},"sha256":{}}}"#,
                json_escape(&f.path),
                json_escape(&sha256_hex(f.content.as_bytes()))
            )
        })
        .collect();

    let summary_json = format!(
        r#"{{"ok":true,"as_of":{},"concepts":{},"finding_count":{},"findings":[{}],"tiers":[{}],"source_hashes":[{}],"svg":{},"outputs":{}}}"#,
        json_escape(&clock.to_rfc3339()),
        bundle.concepts.len(),
        findings.len(),
        findings_json.join(","),
        tiers_json.join(","),
        hashes_json.join(","),
        json_escape(&svg),
        outputs_json
    );
    summary_json
}

fn format_notes(notes_list: Vec<Note>) -> Vec<String> {
    notes_list
        .into_iter()
        .map(|n| format!("{}: {}", n.item, n.text))
        .collect()
}

fn evaluate_osi(files: &[VirtualFile]) -> String {
    let Some(first) = files.first() else {
        return format!(
            r#"{{"ok":false,"error":{},"findings":[]}}"#,
            json_escape("no files supplied")
        );
    };
    let parsed: Result<OsiModel, String> = if first.content.trim_start().starts_with('{') {
        read_osi_model(&first.content)
    } else {
        read_osi_yaml(&first.content)
    };
    let model = match parsed {
        Ok(m) => m,
        Err(err) => {
            return format!(
                r#"{{"ok":false,"error":{},"findings":[]}}"#,
                json_escape(&err)
            );
        }
    };
    let findings: Vec<OsiFinding> = audit_osi(&model);
    let note_strings = format_notes(osi_notes(&model));

    let nodes: Vec<GraphNode> = model
        .datasets
        .iter()
        .map(|d| GraphNode {
            name: d.name.clone(),
            subtitle: format!("{} fields · {} metrics", d.fields.len(), d.metrics.len()),
            has_err: findings
                .iter()
                .any(|f| f.item == d.name || f.item.starts_with(&format!("{}.", d.name))),
        })
        .collect();
    let edges: Vec<GraphEdge> = model
        .relationships
        .iter()
        .map(|r| GraphEdge {
            from: r.from.clone(),
            to: r.to.clone(),
            label: r.name.clone(),
            dangling: findings
                .iter()
                .any(|f| f.code == OsiCode::DanglingRelationshipEndpoint && f.item == r.name),
        })
        .collect();
    let svg = render_entity_graph_svg(
        &format!(
            "OSI MODEL: {} ({} {})",
            model.name,
            findings.len(),
            finding_word(findings.len())
        ),
        &nodes,
        &edges,
    );

    let output_items: Vec<OutputItem<'_>> = findings
        .iter()
        .map(|f| OutputItem {
            rule: f.code.label(),
            file: &first.path,
            line: None,
            detail: &f.detail,
        })
        .collect();
    let outputs_json = format_outputs_json("perishables audit-osi", &output_items, &note_strings);

    let findings_json: Vec<String> = findings
        .iter()
        .map(|f| {
            format!(
                r#"{{"code":{},"item":{},"detail":{},"file":{},"line":null}}"#,
                json_escape(f.code.label()),
                json_escape(&f.item),
                json_escape(&f.detail),
                json_escape(&first.path)
            )
        })
        .collect();

    let field_count: usize = model.datasets.iter().map(|d| d.fields.len()).sum();
    let metric_count: usize = model.metrics.len()
        + model
            .datasets
            .iter()
            .map(|d| d.metrics.len())
            .sum::<usize>();
    format!(
        r#"{{"ok":true,"measures":{},"dimensions":{},"metrics":{},"finding_count":{},"findings":[{}],"svg":{},"outputs":{}}}"#,
        0,
        field_count,
        metric_count,
        findings.len(),
        findings_json.join(","),
        json_escape(&svg),
        outputs_json
    )
}

#[allow(clippy::too_many_lines)]
#[wasm_bindgen]
#[must_use]
pub fn evaluate_semantic_playground(ecosystem: &str, files_json: &str, changed_at: &str) -> String {
    let files = match parse_virtual_files(files_json) {
        Ok(f) => f,
        Err(err) => {
            return format!(
                r#"{{"ok":false,"error":{},"findings":[]}}"#,
                json_escape(&err)
            );
        }
    };
    let eco = ecosystem.trim().to_ascii_lowercase();
    if eco == "osi" {
        return evaluate_osi(&files);
    }

    let Some(first) = files.first() else {
        return format!(
            r#"{{"ok":false,"error":{},"findings":[]}}"#,
            json_escape("no semantic definition files provided")
        );
    };

    let parsed: Result<Definition, String> = match eco.as_str() {
        "dbt" => read_definition(&first.content),
        "ossie" if first.content.trim_start().starts_with('{') => {
            read_ossie_definition(&first.content)
        }
        "ossie" => read_ossie_yaml(&first.content),
        "snowflake" => read_snowflake_definition(&first.content),
        "databricks" => read_databricks_definition(&first.content),
        "cube" if first.content.trim_start().starts_with('{') => {
            read_cube_definition(&first.content)
        }
        "cube" => read_cube_yaml(&first.content),
        "lookml" if files.len() > 1 => {
            let pairs: Vec<(String, String)> = files
                .iter()
                .map(|f| (f.path.clone(), f.content.clone()))
                .collect();
            read_lookml_project(&pairs)
        }
        "lookml" => read_lookml_definition(&first.content),
        "looker" => read_looker_definition(&first.content),
        "atscale" => read_atscale_definition(&first.content),
        other => Err(format!("unsupported ecosystem '{other}'")),
    };

    let mut def = match parsed {
        Ok(d) => d,
        Err(err) => {
            return format!(
                r#"{{"ok":false,"error":{},"findings":[]}}"#,
                json_escape(&err)
            );
        }
    };

    if !changed_at.trim().is_empty() {
        let Some(clock) = AuditClock::parse(changed_at.trim()) else {
            return format!(
                r#"{{"ok":false,"error":{},"findings":[]}}"#,
                json_escape("invalid --changed-at date; expected YYYY-MM-DD or RFC 3339")
            );
        };
        def.changed_at = Some(clock.epoch_seconds);
    }

    let findings = grade(&def);
    let note_strings = format_notes(notes(&def));

    let nodes: Vec<GraphNode> = def
        .model_names
        .iter()
        .map(|name| {
            let m = def.measures.iter().filter(|x| x.model == *name).count();
            let d = def.dimensions.iter().filter(|x| x.model == *name).count();
            GraphNode {
                name: name.clone(),
                subtitle: format!("{m} measures · {d} dimensions"),
                has_err: findings
                    .iter()
                    .any(|f| f.item == *name || f.detail.contains(name)),
            }
        })
        .collect();
    let edges: Vec<GraphEdge> = def
        .relationships
        .iter()
        .map(|r| GraphEdge {
            from: r.left_table.clone(),
            to: r.right_table.clone(),
            label: r.name.clone(),
            dangling: findings
                .iter()
                .any(|f| f.code == Code::DanglingRelationship && f.item == r.name),
        })
        .collect();
    let svg = render_entity_graph_svg(
        &format!(
            "SEMANTIC GRAPH ({eco}) · {} {}",
            findings.len(),
            finding_word(findings.len())
        ),
        &nodes,
        &edges,
    );

    let output_items: Vec<OutputItem<'_>> = findings
        .iter()
        .map(|f| OutputItem {
            rule: f.code.label(),
            file: f.file.as_deref().unwrap_or(&first.path),
            line: f.line,
            detail: &f.detail,
        })
        .collect();
    let outputs_json = format_outputs_json("perishables grade", &output_items, &note_strings);

    let findings_json: Vec<String> = findings
        .iter()
        .map(|f| {
            let line_json = f.line.map_or_else(|| "null".to_string(), |l| l.to_string());
            let file_val = f.file.as_deref().unwrap_or(&first.path);
            format!(
                r#"{{"code":{},"item":{},"detail":{},"file":{},"line":{line_json}}}"#,
                json_escape(f.code.label()),
                json_escape(&f.item),
                json_escape(&f.detail),
                json_escape(file_val)
            )
        })
        .collect();

    format!(
        r#"{{"ok":true,"measures":{},"dimensions":{},"metrics":{},"finding_count":{},"findings":[{}],"svg":{},"outputs":{}}}"#,
        def.measures.len(),
        def.dimensions.len(),
        def.metrics.len(),
        findings.len(),
        findings_json.join(","),
        json_escape(&svg),
        outputs_json
    )
}

#[wasm_bindgen]
#[must_use]
pub fn evaluate_bundle_at(as_of: &str, csv_source: &str, churn_markdown: &str) -> String {
    let clean_hash = sha256_hex(CLEAN_ORDERS_CSV.as_bytes());
    let orders_md = format!(
        "---\nid: sources/orders\ntype: Source\nstatus: stable\ngenerated:\n  at: \"2026-07-01T00:00:00Z\"\nstale_after: \"2027-02-01T00:00:00Z\"\nverified:\n  - by: \"human:data-eng\"\n    at: \"2026-07-05T00:00:00Z\"\nsources:\n  - id: orders\n    resource: /data/orders.csv\n    sha256: {clean_hash}\n---\n\nPrimary order extract[^orders].\n\n[^orders]: [Orders extract](/data/orders.csv)\n"
    );
    let payload = json_files_array(&[
        ("data/orders.csv", csv_source),
        ("sources/orders.md", &orders_md),
        ("metrics/churn.md", churn_markdown),
    ]);
    evaluate_okf_playground(as_of, &payload)
}

#[wasm_bindgen]
#[must_use]
pub fn grade_semantic_snippet(ecosystem: &str, source: &str) -> String {
    let payload = json_files_array(&[("snippet", source)]);
    evaluate_semantic_playground(ecosystem, &payload, "")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trust_decay_flips_clean_to_stale_to_drift() {
        let churn = "---\nid: metrics/churn\ntype: Metric\nstatus: stable\ngenerated:\n  at: \"2026-07-01T00:00:00Z\"\nstale_after: \"2027-01-15T00:00:00Z\"\nverified:\n  - by: \"human:analyst\"\n    at: \"2026-07-10T00:00:00Z\"\n---\n\nMonthly logo churn rate.\n";
        let early = evaluate_bundle_at("2026-09-01", CLEAN_ORDERS_CSV, churn);
        assert!(early.contains(r#""finding_count":0"#), "{early}");

        let late = evaluate_bundle_at("2027-02-05", CLEAN_ORDERS_CSV, churn);
        assert!(late.contains("STALE_BUT_STABLE"), "{late}");

        let drifted = evaluate_bundle_at("2026-09-01", "order_id,amount_cents\n1,99999\n", churn);
        assert!(drifted.contains("SOURCE_DRIFT"), "{drifted}");
    }

    #[test]
    fn all_six_presets_evaluate_with_expected_verdicts() {
        let presets = parse_json(&get_presets_json()).expect("valid presets JSON");
        let arr = presets.as_list().expect("array of 6 presets");
        assert_eq!(arr.len(), 6);

        let rev_files = json_files_array(&[
            ("metrics/revenue.md", &preset_revenue_md()),
            ("metrics/arr.md", preset_arr_md()),
            ("metrics/legacy_arr.md", preset_legacy_arr_md()),
            ("data/orders.csv", CLEAN_ORDERS_CSV),
        ]);
        let r1 = evaluate_okf_playground("2026-11-20", &rev_files);
        assert!(r1.contains("LAPSED_VERIFICATION"), "{r1}");
        assert!(r1.contains("STALE_BUT_STABLE"), "{r1}");
        assert!(!r1.contains("SOURCE_DRIFT"), "{r1}");

        let drift_files = json_files_array(&[
            ("metrics/gmv.md", &preset_drift_gmv_md()),
            (
                "data/ledger.csv",
                "txn_id,region,amount_usd\ntxn_101,US,48201\ntxn_102,EU,31800\n",
            ),
        ]);
        let r2 = evaluate_okf_playground("2026-10-01", &drift_files);
        assert!(r2.contains("SOURCE_DRIFT"), "{r2}");

        let clean_drift_files = json_files_array(&[
            ("metrics/gmv.md", &preset_drift_gmv_md()),
            ("data/ledger.csv", CLEAN_LEDGER_CSV),
        ]);
        let r2_clean = evaluate_okf_playground("2026-10-01", &clean_drift_files);
        assert!(r2_clean.contains(r#""finding_count":0"#), "{r2_clean}");

        let lookml_res =
            evaluate_semantic_playground("lookml", &get_ecosystem_sample("lookml"), "");
        assert!(lookml_res.contains(r#""finding_count":1"#), "{lookml_res}");
        assert!(lookml_res.contains("orders.view.lkml"), "{lookml_res}");

        let snow_res = evaluate_semantic_playground(
            "snowflake",
            &get_ecosystem_sample("snowflake"),
            "2026-11-20",
        );
        assert!(snow_res.contains("LAPSED_VERIFIED_QUERY"), "{snow_res}");
        assert!(snow_res.contains("DANGLING_RELATIONSHIP"), "{snow_res}");

        let osi_res = evaluate_semantic_playground("osi", &get_ecosystem_sample("osi"), "");
        assert!(osi_res.contains("METRIC_SCOPE_VIOLATION"), "{osi_res}");
        assert!(osi_res.contains("SHARED_NAMESPACE_COLLISION"), "{osi_res}");

        let dbt_res = evaluate_semantic_playground("dbt", &get_ecosystem_sample("dbt"), "");
        assert!(dbt_res.contains("DANGLING_METRIC_REFERENCE"), "{dbt_res}");
    }
}
