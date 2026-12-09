//! Integration tests for the zero-dependency JSON-RPC 2.0 MCP server.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use perishables::mcp::serve_reader;
use perishables_semantic::{Json, parse_json};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates dir")
        .parent()
        .expect("repo root")
        .to_path_buf()
}

#[test]
fn mcp_serve_reader_handles_initialize_tools_and_calls() {
    let root = repo_root();
    let clean_bundle = root
        .join("corpus/fixtures/clean-team-verified")
        .display()
        .to_string()
        .replace('\\', "/");
    let lookml_view = root
        .join("crates/perishables-semantic/tests/fixtures/project/orders.view.lookml")
        .display()
        .to_string()
        .replace('\\', "/");
    let requests = [
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#.to_string(),
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#.to_string(),
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#.to_string(),
        format!(
            r#"{{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{{"name":"perishables_audit","arguments":{{"bundle_path":"{clean_bundle}","as_of":"2026-11-20","no_exec":true}}}}}}"#,
        ),
        format!(
            r#"{{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{{"name":"perishables_drift","arguments":{{"bundle_path":"{clean_bundle}"}}}}}}"#,
        ),
        format!(
            r#"{{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{{"name":"perishables_grade","arguments":{{"paths":["{lookml_view}"]}}}}}}"#,
        ),
        r#"{"jsonrpc":"2.0","id":6,"method":"unknown/method"}"#.to_string(),
    ];
    let payload = requests.join("\n") + "\n";
    let mut output = Vec::new();
    serve_reader(payload.as_bytes(), &mut output).expect("serve_reader succeeds");

    let text = String::from_utf8(output).expect("valid utf8 responses");
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 6, "notification produces no response: {text}");

    let init: Json = parse_json(lines[0]).expect("valid initialize json");
    assert_eq!(
        init.get("result")
            .and_then(|r| r.get("serverInfo"))
            .and_then(|s| s.get("name"))
            .and_then(Json::as_str),
        Some("perishables")
    );

    let list: Json = parse_json(lines[1]).expect("valid tools/list json");
    assert_eq!(
        list.get("result")
            .and_then(|r| r.get("tools"))
            .and_then(Json::as_list)
            .map(<[Json]>::len),
        Some(3)
    );

    let audit_resp: Json = parse_json(lines[2]).expect("valid audit response");
    assert_eq!(
        audit_resp.get("result").and_then(|r| r.get("isError")),
        Some(&Json::Bool(false))
    );

    let drift_resp: Json = parse_json(lines[3]).expect("valid drift response");
    assert_eq!(
        drift_resp.get("result").and_then(|r| r.get("isError")),
        Some(&Json::Bool(false))
    );

    let grade_resp: Json = parse_json(lines[4]).expect("valid grade response");
    assert_eq!(
        grade_resp.get("result").and_then(|r| r.get("isError")),
        Some(&Json::Bool(false))
    );

    let err_resp: Json = parse_json(lines[5]).expect("valid error response");
    assert_eq!(
        err_resp.get("error").and_then(|e| e.get("code")),
        Some(&Json::Number("-32601".to_string()))
    );
}

#[test]
fn mcp_binary_stdio_roundtrip() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_perishables"))
        .arg("mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn perishables mcp");

    {
        let stdin = child.stdin.as_mut().expect("piped stdin");
        writeln!(stdin, r#"{{"jsonrpc":"2.0","id":1,"method":"ping"}}"#).expect("write ping");
    }
    let output = child.wait_with_output().expect("wait for mcp binary");
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).expect("utf8 stdout");
    let resp = parse_json(stdout.trim()).expect("valid json-rpc response");
    assert_eq!(resp.get("id"), Some(&Json::Number("1".to_string())));
    assert!(resp.get("result").is_some());
}
