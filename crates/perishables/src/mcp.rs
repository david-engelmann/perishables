//! Zero-dependency JSON-RPC 2.0 Model Context Protocol (MCP) server over stdio.
//!
//! Reads one JSON-RPC request per line from standard input and writes one
//! single-line JSON-RPC response per request to standard output, exposing
//! `perishables_audit`, `perishables_drift`, `perishables_grade`,
//! `perishables_audit_osi`, `perishables_refresh_hashes`, `perishables_init`,
//! and the `perishables://taxonomy` resource without external crates.

use std::fs;
use std::io::{self, BufRead, BufWriter, Write};
use std::path::Path;
use std::process::ExitCode;

use perishables_core::{
    AuditClock, Bundle, Finding, check_currency, check_drift, check_empty, check_freshness,
    check_provenance, check_supersession, info_notes, recompute_tier, sort_findings,
};
use perishables_semantic::{Definition, Json, parse_json};

use crate::bundle_ops::{init_bundle, refresh_hashes};
use crate::execute::{ExecConfig, findings_from_reports, run_computations};
use crate::render::{
    GradeBatchEntry, OutputFormat, json_str, render_audit, render_drift, render_grade_batch,
    render_osi_audit, taxonomy_json,
};

const PROTOCOL_VERSION: &str = "2024-11-05";

enum RpcError {
    ParseError(String),
    InvalidParams(String),
    MethodNotFound(String),
    ToolFailed(String),
}

impl RpcError {
    const fn code(&self) -> i32 {
        match self {
            Self::ParseError(_) => -32700,
            Self::MethodNotFound(_) => -32601,
            Self::InvalidParams(_) => -32602,
            Self::ToolFailed(_) => -32000,
        }
    }

    fn message(&self) -> &str {
        match self {
            Self::ParseError(m)
            | Self::MethodNotFound(m)
            | Self::InvalidParams(m)
            | Self::ToolFailed(m) => m,
        }
    }
}

fn format_id(id: Option<&Json>) -> String {
    match id {
        None | Some(Json::Null) => "null".to_string(),
        Some(Json::Number(n)) => n.clone(),
        Some(Json::Str(s)) => json_str(s),
        Some(Json::Bool(b)) => b.to_string(),
        Some(_) => "null".to_string(),
    }
}

fn rpc_ok(id: Option<&Json>, result_json: &str) -> String {
    format!(
        r#"{{"jsonrpc":"2.0","id":{},"result":{}}}"#,
        format_id(id),
        result_json
    )
}

fn rpc_err(id: Option<&Json>, err: &RpcError) -> String {
    format!(
        r#"{{"jsonrpc":"2.0","id":{},"error":{{"code":{},"message":{}}}}}"#,
        format_id(id),
        err.code(),
        json_str(err.message())
    )
}

fn mcp_tool_result(text: &str, is_error: bool) -> String {
    format!(
        r#"{{"content":[{{"type":"text","text":{}}}],"isError":{}}}"#,
        json_str(text),
        is_error
    )
}

fn json_bool(val: &Json, key: &str, default: bool) -> Result<bool, RpcError> {
    match val.get(key) {
        None | Some(Json::Null) => Ok(default),
        Some(Json::Bool(b)) => Ok(*b),
        Some(_) => Err(RpcError::InvalidParams(format!(
            "parameter '{key}' must be a boolean"
        ))),
    }
}

fn required_str<'a>(val: &'a Json, key: &str) -> Result<&'a str, RpcError> {
    val.get(key)
        .and_then(Json::as_str)
        .ok_or_else(|| RpcError::InvalidParams(format!("missing string parameter '{key}'")))
}

const TAXONOMY_URI: &str = "perishables://taxonomy";

fn tools_list_json() -> String {
    concat!(
        r#"{"tools":["#,
        r#"{"name":"perishables_audit","description":"Audit an Open Knowledge Format bundle at a pinned RFC 3339 or YYYY-MM-DD as-of instant.","annotations":{"readOnlyHint":true,"destructiveHint":false,"idempotentHint":true,"openWorldHint":false},"inputSchema":{"type":"object","properties":{"bundle_path":{"type":"string","description":"Path to OKF bundle directory"},"as_of":{"type":"string","description":"Pinned RFC 3339 timestamp or YYYY-MM-DD date"},"no_exec":{"type":"boolean","description":"Skip executing Attested Computation Python blocks (defaults to true)"},"allow_empty":{"type":"boolean","description":"Permit bundles with zero OKF concepts (defaults to false)"}},"required":["bundle_path","as_of"]}},"#,
        r#"{"name":"perishables_drift","description":"Check SHA-256 source file drift across an Open Knowledge Format bundle.","annotations":{"readOnlyHint":true,"destructiveHint":false,"idempotentHint":true,"openWorldHint":false},"inputSchema":{"type":"object","properties":{"bundle_path":{"type":"string","description":"Path to OKF bundle directory"}},"required":["bundle_path"]}},"#,
        r#"{"name":"perishables_grade","description":"Grade semantic-layer definitions (dbt, Ossie, Snowflake, Databricks, Cube, Looker/LookML, AtScale).","annotations":{"readOnlyHint":true,"destructiveHint":false,"idempotentHint":true,"openWorldHint":false},"inputSchema":{"type":"object","properties":{"paths":{"type":"array","items":{"type":"string"},"description":"Paths to semantic-layer definition files"},"ecosystem":{"type":"string","description":"Optional ecosystem override: dbt, ossie, snowflake, databricks, cube, looker, or atscale"},"changed_at":{"type":"string","description":"Optional Snowflake change timestamp (YYYY-MM-DD or RFC 3339)"}},"required":["paths"]}},"#,
        r#"{"name":"perishables_audit_osi","description":"Audit an Apache OSI / Ossie model against its own dataset, field, key, and metric declarations.","annotations":{"readOnlyHint":true,"destructiveHint":false,"idempotentHint":true,"openWorldHint":false},"inputSchema":{"type":"object","properties":{"path":{"type":"string","description":"Path to .yaml/.yml or .json OSI model"}},"required":["path"]}},"#,
        r#"{"name":"perishables_refresh_hashes","description":"Verify or update source SHA-256 hashes inside OKF concept frontmatter.","annotations":{"readOnlyHint":false,"destructiveHint":false,"idempotentHint":true,"openWorldHint":false},"inputSchema":{"type":"object","properties":{"bundle_path":{"type":"string","description":"Path to OKF bundle directory"},"check":{"type":"boolean","description":"Verify without modifying files (defaults to true)"}},"required":["bundle_path"]}},"#,
        r#"{"name":"perishables_init","description":"Scaffold a verified OKF v0.3 bundle pinned to --as-of with zero ambient clock reads.","annotations":{"readOnlyHint":false,"destructiveHint":false,"idempotentHint":false,"openWorldHint":false},"inputSchema":{"type":"object","properties":{"dir":{"type":"string","description":"Target bundle directory"},"as_of":{"type":"string","description":"Pinned RFC 3339 timestamp or YYYY-MM-DD date"},"title":{"type":"string","description":"Optional bundle title"}},"required":["dir","as_of"]}}"#,
        r#"]}"#
    )
    .to_string()
}

fn resources_list_json() -> String {
    format!(
        r#"{{"resources":[{{"uri":{},"name":"perishables_finding_taxonomy","description":"Deterministic JSON catalog of all OKF, semantic-layer, and OSI finding codes.","mimeType":"application/json"}}]}}"#,
        json_str(TAXONOMY_URI)
    )
}

fn read_mcp_resource(args: &Json) -> Result<String, RpcError> {
    let uri = required_str(args, "uri")?;
    if uri != TAXONOMY_URI {
        return Err(RpcError::InvalidParams(format!(
            "unknown resource uri '{uri}'"
        )));
    }
    Ok(format!(
        r#"{{"contents":[{{"uri":{},"mimeType":"application/json","text":{}}}]}}"#,
        json_str(TAXONOMY_URI),
        json_str(&taxonomy_json())
    ))
}

fn is_lookml_path(path: &str) -> bool {
    path.ends_with(".lookml") || path.ends_with(".lkml")
}

fn detect_ecosystem_single(first: &str) -> Option<(&'static str, &'static str)> {
    if is_lookml_path(first) {
        return Some(("looker", "GRADE-LOOKER"));
    }
    if first.ends_with(".js") {
        return Some(("cube", "GRADE-CUBE"));
    }
    let text = fs::read_to_string(first).ok()?;
    if first.ends_with(".yaml") || first.ends_with(".yml") {
        if text.contains("cubes:") {
            return Some(("cube", "GRADE-CUBE"));
        }
        if text.contains("datasets:") {
            return Some(("ossie", "GRADE-OSSIE"));
        }
        if text.contains("tables:") || text.contains("verified_queries:") {
            return Some(("snowflake", "GRADE-SNOWFLAKE"));
        }
        return None;
    }
    if text.contains("\"semantic_models\"") {
        return Some(("dbt", "GRADE-DBT"));
    }
    if text.contains("\"datasets\"") {
        return Some(("ossie", "GRADE-OSSIE"));
    }
    if text.contains("\"data_sources\"") || text.contains("\"benchmarks\"") {
        return Some(("databricks", "GRADE-DATABRICKS"));
    }
    if text.contains("\"cubes\"") {
        return Some(("cube", "GRADE-CUBE"));
    }
    if text.contains("\"views\"") || text.contains("\"explores\"") {
        return Some(("looker", "GRADE-LOOKER"));
    }
    if text.contains("\"hierarchies\"") || text.contains("\"calculation_groups\"") {
        return Some(("atscale", "GRADE-ATSCALE"));
    }
    None
}

fn ecosystem_tag(name: &str) -> Option<(&'static str, &'static str)> {
    match name.trim().to_ascii_lowercase().as_str() {
        "dbt" => Some(("dbt", "GRADE-DBT")),
        "ossie" => Some(("ossie", "GRADE-OSSIE")),
        "snowflake" => Some(("snowflake", "GRADE-SNOWFLAKE")),
        "databricks" => Some(("databricks", "GRADE-DATABRICKS")),
        "cube" => Some(("cube", "GRADE-CUBE")),
        "looker" | "lookml" => Some(("looker", "GRADE-LOOKER")),
        "atscale" => Some(("atscale", "GRADE-ATSCALE")),
        _ => None,
    }
}

fn load_semantic(
    paths: &[String],
    ecosystem: &str,
    changed_at: Option<i64>,
) -> Result<Definition, RpcError> {
    let mut def = if ecosystem == "looker" && is_lookml_path(&paths[0]) {
        if paths.len() > 1 {
            let files = read_project_files(paths)?;
            perishables_semantic::read_lookml_project(&files)
                .map_err(|e| RpcError::ToolFailed(format!("cannot parse LookML project: {e}")))?
        } else {
            let text = fs::read_to_string(&paths[0])
                .map_err(|e| RpcError::ToolFailed(format!("cannot read {}: {e}", paths[0])))?;
            perishables_semantic::read_lookml_definition(&text)
                .map_err(|e| RpcError::ToolFailed(format!("cannot parse {}: {e}", paths[0])))?
        }
    } else if ecosystem == "cube" && paths.len() > 1 {
        let files = read_project_files(paths)?;
        perishables_semantic::read_cube_project(&files)
            .map_err(|e| RpcError::ToolFailed(format!("cannot parse Cube project: {e}")))?
    } else {
        let p = &paths[0];
        let text = fs::read_to_string(p)
            .map_err(|e| RpcError::ToolFailed(format!("cannot read {p}: {e}")))?;
        let reader: fn(&str) -> Result<Definition, String> = match ecosystem {
            "dbt" => perishables_semantic::read_definition,
            "ossie" if p.ends_with(".yaml") || p.ends_with(".yml") => {
                perishables_semantic::read_ossie_yaml
            }
            "ossie" => perishables_semantic::read_ossie_definition,
            "snowflake" => perishables_semantic::read_snowflake_definition,
            "databricks" => perishables_semantic::read_databricks_definition,
            "cube" if p.ends_with(".yaml") || p.ends_with(".yml") => {
                perishables_semantic::read_cube_yaml
            }
            "cube" if p.ends_with(".js") => perishables_semantic::read_cube_js,
            "cube" => perishables_semantic::read_cube_definition,
            "looker" => perishables_semantic::read_looker_definition,
            "atscale" => perishables_semantic::read_atscale_definition,
            _ => {
                return Err(RpcError::InvalidParams(format!(
                    "unknown ecosystem '{ecosystem}'"
                )));
            }
        };
        reader(&text).map_err(|e| RpcError::ToolFailed(format!("cannot parse {p}: {e}")))?
    };
    if ecosystem == "snowflake"
        && let Some(ts) = changed_at
    {
        def.changed_at = Some(ts);
    }
    Ok(def)
}

fn read_project_files(paths: &[String]) -> Result<Vec<(String, String)>, RpcError> {
    let mut files = Vec::with_capacity(paths.len());
    for p in paths {
        let text = fs::read_to_string(p)
            .map_err(|e| RpcError::ToolFailed(format!("cannot read {p}: {e}")))?;
        files.push((p.clone(), text));
    }
    Ok(files)
}

fn call_audit(args: &Json) -> Result<String, RpcError> {
    let bundle_path = required_str(args, "bundle_path")?;
    let as_of_raw = required_str(args, "as_of")?;
    let no_exec = json_bool(args, "no_exec", true)?;
    let allow_empty = json_bool(args, "allow_empty", false)?;
    let clock = AuditClock::parse(as_of_raw)
        .ok_or_else(|| RpcError::InvalidParams(format!("unparseable as_of '{as_of_raw}'")))?;
    let bundle = Bundle::load(Path::new(bundle_path))
        .map_err(|e| RpcError::ToolFailed(format!("cannot load bundle {bundle_path}: {e}")))?;

    let tiers: Vec<_> = bundle
        .concepts
        .iter()
        .map(|c| recompute_tier(c, &clock))
        .collect();
    let config = ExecConfig {
        enabled: !no_exec,
        ..ExecConfig::from_env()
    };
    let reports = run_computations(&bundle, &config);
    let notes = info_notes(&bundle, &clock);
    let mut findings: Vec<Finding> = check_currency(&bundle, &clock);
    findings.extend(check_supersession(&bundle));
    findings.extend(check_freshness(&bundle, &clock));
    findings.extend(check_provenance(&bundle));
    findings.extend(check_drift(&bundle));
    findings.extend(findings_from_reports(&reports));
    if !allow_empty {
        findings.extend(check_empty(&bundle));
    }
    sort_findings(&mut findings);

    let canonical_as_of = clock.to_rfc3339();
    let rendered = render_audit(
        OutputFormat::Json,
        bundle_path,
        &canonical_as_of,
        &tiers,
        &reports,
        &notes,
        &findings,
        false,
    );
    Ok(mcp_tool_result(&rendered, false))
}

fn call_drift(args: &Json) -> Result<String, RpcError> {
    let bundle_path = required_str(args, "bundle_path")?;
    let bundle = Bundle::load(Path::new(bundle_path))
        .map_err(|e| RpcError::ToolFailed(format!("cannot load bundle {bundle_path}: {e}")))?;
    let findings = check_drift(&bundle);
    let rendered = render_drift(OutputFormat::Json, bundle_path, &findings);
    Ok(mcp_tool_result(&rendered, false))
}

fn call_grade(args: &Json) -> Result<String, RpcError> {
    let raw_paths = args
        .get("paths")
        .and_then(Json::as_list)
        .ok_or_else(|| RpcError::InvalidParams("missing string array parameter 'paths'".into()))?;
    let mut paths = Vec::with_capacity(raw_paths.len());
    for item in raw_paths {
        let s = item
            .as_str()
            .ok_or_else(|| RpcError::InvalidParams("'paths' elements must be strings".into()))?;
        paths.push(s.to_string());
    }
    if paths.is_empty() {
        return Err(RpcError::InvalidParams("'paths' must not be empty".into()));
    }
    let explicit_eco = match args.get("ecosystem") {
        None | Some(Json::Null) => None,
        Some(Json::Str(raw)) => Some(
            ecosystem_tag(raw)
                .ok_or_else(|| RpcError::InvalidParams(format!("unknown ecosystem '{raw}'")))?,
        ),
        Some(_) => {
            return Err(RpcError::InvalidParams(
                "'ecosystem' must be a string".into(),
            ));
        }
    };
    let changed_at = match args.get("changed_at") {
        None | Some(Json::Null) => None,
        Some(Json::Str(raw)) => Some(
            AuditClock::parse(raw)
                .map(|c| c.epoch_seconds)
                .ok_or_else(|| {
                    RpcError::InvalidParams(format!("unparseable changed_at '{raw}'"))
                })?,
        ),
        Some(_) => {
            return Err(RpcError::InvalidParams(
                "'changed_at' must be a string".into(),
            ));
        }
    };

    let mut lookml = Vec::new();
    let mut cube = Vec::new();
    let mut others = Vec::new();
    for p in &paths {
        if is_lookml_path(p) && explicit_eco.is_none_or(|(e, _)| e == "looker") {
            lookml.push(p.clone());
        } else if explicit_eco.is_some_and(|(e, _)| e == "cube")
            || (explicit_eco.is_none()
                && detect_ecosystem_single(p).is_some_and(|(e, _)| e == "cube"))
        {
            cube.push(p.clone());
        } else {
            others.push(p.clone());
        }
    }

    let mut batch = Vec::new();
    if !lookml.is_empty() {
        let def = load_semantic(&lookml, "looker", None)?;
        let findings = perishables_semantic::grade(&def);
        let notes = perishables_semantic::notes(&def);
        batch.push(GradeBatchEntry {
            tag: "GRADE-LOOKER".to_string(),
            ecosystem: "looker".to_string(),
            primary_file: lookml[0].clone(),
            def,
            findings,
            notes,
        });
    }
    if !cube.is_empty() {
        let def = load_semantic(&cube, "cube", None)?;
        let findings = perishables_semantic::grade(&def);
        let notes = perishables_semantic::notes(&def);
        batch.push(GradeBatchEntry {
            tag: "GRADE-CUBE".to_string(),
            ecosystem: "cube".to_string(),
            primary_file: cube[0].clone(),
            def,
            findings,
            notes,
        });
    }
    for p in &others {
        let (eco, tag) = match explicit_eco {
            Some(pair) => pair,
            None => detect_ecosystem_single(p).ok_or_else(|| {
                RpcError::InvalidParams(format!(
                    "could not infer semantic ecosystem for '{p}'; supply 'ecosystem'"
                ))
            })?,
        };
        let def = load_semantic(std::slice::from_ref(p), eco, changed_at)?;
        let findings = perishables_semantic::grade(&def);
        let notes = perishables_semantic::notes(&def);
        batch.push(GradeBatchEntry {
            tag: tag.to_string(),
            ecosystem: eco.to_string(),
            primary_file: p.clone(),
            def,
            findings,
            notes,
        });
    }

    let rendered = render_grade_batch(OutputFormat::Json, &batch);
    Ok(mcp_tool_result(&rendered, false))
}

fn call_audit_osi(args: &Json) -> Result<String, RpcError> {
    let path = required_str(args, "path")?;
    let text = fs::read_to_string(path)
        .map_err(|e| RpcError::ToolFailed(format!("cannot read {path}: {e}")))?;
    let model = if path.ends_with(".yaml") || path.ends_with(".yml") {
        perishables_semantic::read_osi_yaml(&text)
    } else {
        perishables_semantic::read_osi_model(&text)
    }
    .map_err(|e| RpcError::ToolFailed(format!("cannot parse OSI model {path}: {e}")))?;
    let findings = perishables_semantic::audit_osi(&model);
    let notes = perishables_semantic::osi_notes(&model);
    let rendered = render_osi_audit(OutputFormat::Json, path, &model, &findings, &notes);
    Ok(mcp_tool_result(&rendered, false))
}

fn call_refresh_hashes(args: &Json) -> Result<String, RpcError> {
    let bundle_path = required_str(args, "bundle_path")?;
    let check_only = json_bool(args, "check", true)?;
    let report = refresh_hashes(Path::new(bundle_path), check_only)
        .map_err(|e| RpcError::ToolFailed(format!("refresh-hashes failed: {e}")))?;
    let mut updates_json = String::new();
    for (idx, u) in report.updates.iter().enumerate() {
        if idx > 0 {
            updates_json.push(',');
        }
        let prev = u
            .previous_sha256
            .as_deref()
            .map_or_else(|| "null".to_string(), json_str);
        updates_json.push_str(&format!(
            "{{\"concept_file\":{},\"resource\":{},\"previous_sha256\":{prev},\"computed_sha256\":{}}}",
            json_str(&u.concept_file),
            json_str(&u.resource),
            json_str(&u.computed_sha256)
        ));
    }
    let text = format!(
        "{{\"schema_version\":\"1\",\"tool\":\"perishables\",\"command\":\"refresh-hashes\",\"check_only\":{},\"checked_sources\":{},\"changed_count\":{},\"updates\":[{updates_json}]}}",
        check_only,
        report.checked_sources,
        report.updates.len()
    );
    Ok(mcp_tool_result(&text, false))
}

fn call_init(args: &Json) -> Result<String, RpcError> {
    let dir = required_str(args, "dir")?;
    let as_of = required_str(args, "as_of")?;
    let title = match args.get("title") {
        None | Some(Json::Null) => None,
        Some(Json::Str(s)) => Some(s.as_str()),
        Some(_) => {
            return Err(RpcError::InvalidParams(
                "parameter 'title' must be a string".into(),
            ));
        }
    };
    let report = init_bundle(Path::new(dir), as_of, title)
        .map_err(|e| RpcError::ToolFailed(format!("init failed: {e}")))?;
    let text = format!(
        "{{\"schema_version\":\"1\",\"tool\":\"perishables\",\"command\":\"init\",\"root\":{},\"as_of\":{},\"source_sha256\":{}}}",
        json_str(&report.root.display().to_string().replace('\\', "/")),
        json_str(&report.as_of),
        json_str(&report.source_sha256)
    );
    Ok(mcp_tool_result(&text, false))
}

fn handle_request(req: &Json) -> Option<String> {
    let id = req.get("id");
    let method = match req.get("method").and_then(Json::as_str) {
        Some(m) => m,
        None => {
            return id.map(|_| {
                rpc_err(
                    id,
                    &RpcError::InvalidParams("missing string 'method'".to_string()),
                )
            });
        }
    };
    if method.starts_with("notifications/") || id.is_none() {
        return None;
    }

    let params = req.get("params");
    let outcome: Result<String, RpcError> = match method {
        "initialize" => Ok(format!(
            r#"{{"protocolVersion":{},"capabilities":{{"tools":{{}},"resources":{{}}}},"serverInfo":{{"name":"perishables","version":{}}}}}"#,
            json_str(PROTOCOL_VERSION),
            json_str(env!("CARGO_PKG_VERSION"))
        )),
        "ping" => Ok("{}".to_string()),
        "tools/list" => Ok(tools_list_json()),
        "resources/list" => Ok(resources_list_json()),
        "resources/read" => params
            .ok_or_else(|| RpcError::InvalidParams("missing 'params'".into()))
            .and_then(read_mcp_resource),
        "tools/call" => {
            let p = params.ok_or_else(|| RpcError::InvalidParams("missing 'params'".into()));
            p.and_then(|param_obj| {
                let name = required_str(param_obj, "name")?;
                let empty = Json::Map(Vec::new());
                let args = param_obj.get("arguments").unwrap_or(&empty);
                match name {
                    "perishables_audit" => call_audit(args),
                    "perishables_drift" => call_drift(args),
                    "perishables_grade" => call_grade(args),
                    "perishables_audit_osi" => call_audit_osi(args),
                    "perishables_refresh_hashes" => call_refresh_hashes(args),
                    "perishables_init" => call_init(args),
                    other => Err(RpcError::MethodNotFound(format!("unknown tool '{other}'"))),
                }
            })
        }
        other => Err(RpcError::MethodNotFound(format!(
            "unsupported method '{other}'"
        ))),
    };

    Some(match outcome {
        Ok(result) => rpc_ok(id, &result),
        Err(err) => rpc_err(id, &err),
    })
}

/// Serve JSON-RPC 2.0 MCP requests line-by-line from `reader` onto `writer`.
///
/// Blank lines are skipped cleanly, notifications (`id` omitted or
/// `notifications/*`) emit no output, and every response is flushed before
/// reading the next line.
///
/// # Errors
///
/// Propagates underlying I/O errors from reading `reader` or writing `writer`.
pub fn serve_reader<R: BufRead, W: Write>(mut reader: R, writer: &mut W) -> io::Result<()> {
    let mut line = String::new();
    loop {
        line.clear();
        let read = reader.read_line(&mut line)?;
        if read == 0 {
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let response = match parse_json(trimmed) {
            Ok(req) => handle_request(&req),
            Err(err) => Some(rpc_err(None, &RpcError::ParseError(err))),
        };
        if let Some(resp) = response {
            writeln!(writer, "{resp}")?;
            writer.flush()?;
        }
    }
    Ok(())
}

/// Run the stdio MCP server against process `stdin` and `stdout`.
pub fn run_mcp_stdio() -> ExitCode {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut writer = BufWriter::new(stdout.lock());
    match serve_reader(stdin.lock(), &mut writer) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("mcp stdio error: {err}");
            ExitCode::from(2)
        }
    }
}
