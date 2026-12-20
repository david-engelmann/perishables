//! End-to-end binary integration tests for the `perishables` CLI.

use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

use perishables::completions::{Shell, completions_script};

static CLI_TEST_SEQ: AtomicU64 = AtomicU64::new(0);

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_perishables")
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates dir")
        .parent()
        .expect("repo root")
        .to_path_buf()
}

fn join_posix(mut base: PathBuf, rel: &str) -> PathBuf {
    for part in rel.split('/') {
        if !part.is_empty() {
            base.push(part);
        }
    }
    base
}

fn corpus_fixture(name: &str) -> PathBuf {
    join_posix(repo_root(), &format!("corpus/fixtures/{name}"))
}

fn semantic_fixture(rel: &str) -> PathBuf {
    join_posix(
        repo_root(),
        &format!("crates/perishables-semantic/tests/fixtures/{rel}"),
    )
}

fn run_cli(args: &[&str]) -> Output {
    Command::new(bin())
        .current_dir(repo_root())
        .args(args)
        .output()
        .expect("execute perishables binary")
}

fn temp_path(label: &str) -> PathBuf {
    let seq = CLI_TEST_SEQ.fetch_add(1, Ordering::SeqCst);
    std::env::temp_dir().join(format!(
        "perishables-bin-{label}-{}-{seq}",
        std::process::id()
    ))
}

#[test]
fn help_and_version_exit_zero_across_all_subcommands() {
    for args in [
        &["--help"][..],
        &["-h"],
        &["help"],
        &["help", "audit"],
        &["help", "completions"],
        &["--version"],
        &["-V"],
        &["audit", "--help"],
        &["corpus", "-h"],
        &["completions", "--help"],
        &["drift", "--help"],
        &["grade", "--help"],
        &["grade-dbt", "--help"],
        &["grade-ossie", "--help"],
        &["audit-osi", "--help"],
        &["audit-osi-mapping", "--help"],
        &["audit-osi-ontology", "--help"],
        &["grade-snowflake", "--help"],
        &["grade-databricks", "--help"],
        &["grade-cube", "--help"],
        &["grade-looker", "--help"],
        &["grade-atscale", "--help"],
    ] {
        let out = run_cli(args);
        assert_eq!(
            out.status.code(),
            Some(0),
            "expected exit 0 for {args:?}, stderr={}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(!out.stdout.is_empty());
    }

    let ver = run_cli(&["--version"]);
    assert_eq!(
        String::from_utf8_lossy(&ver.stdout).trim(),
        format!("perishables {}", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn completions_subcommand_prints_the_library_script_for_each_shell() {
    for shell in Shell::ALL {
        let out = run_cli(&["completions", shell.as_str()]);
        assert_eq!(
            out.status.code(),
            Some(0),
            "expected exit 0 for completions {}, stderr={}",
            shell.as_str(),
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(
            out.stdout,
            completions_script(shell).as_bytes(),
            "binary output must be the library script for {}",
            shell.as_str()
        );
    }

    let pwsh = run_cli(&["completions", "pwsh"]);
    assert_eq!(pwsh.status.code(), Some(0));
    assert_eq!(
        pwsh.stdout,
        completions_script(Shell::PowerShell).as_bytes()
    );
}

#[test]
fn invalid_flags_and_missing_arguments_exit_two() {
    let clean = corpus_fixture("clean-healthy-chain");
    let clean_s = clean.to_str().unwrap();
    let inside_out = clean.join("inside-report.txt");
    let inside_s = inside_out.to_str().unwrap();

    for args in [
        &[][..],
        &["unknown-subcommand"],
        &["audit"],
        &["audit", clean_s],
        &["audit", clean_s, "--as-of", "2026-02-29"],
        &["audit", clean_s, "--as-of=2026-11-20", "--bogus"],
        &["audit", clean_s, "extra", "--as-of", "2026-11-20"],
        &["audit", clean_s, "--as-of=2026-11-20", "--format=xml"],
        &["audit", clean_s, "--as-of=2026-11-20", "--output", inside_s],
        &["drift"],
        &["completions"],
        &["completions", "tcsh"],
        &["completions", "bash", "zsh"],
        &["grade-dbt"],
        &[
            "grade-snowflake",
            "--changed-at=not-a-date",
            "nonexistent.yaml",
        ],
    ] {
        let out = run_cli(args);
        assert_eq!(
            out.status.code(),
            Some(2),
            "expected exit 2 for {args:?}, got {:?}",
            out.status.code()
        );
    }
    assert!(
        !inside_out.exists(),
        "must never create report inside bundle"
    );
}

#[test]
fn audit_is_byte_identical_and_supports_no_exec_timing_and_output_formats() {
    let clean = corpus_fixture("clean-healthy-chain");
    let clean_s = clean.to_str().unwrap();
    let r1 = run_cli(&["audit", clean_s, "--as-of", "2026-11-20"]);
    let r2 = run_cli(&["audit", "--as-of=2026-11-20", clean_s]);
    assert_eq!(r1.status.code(), Some(0));
    assert_eq!(
        r1.stdout, r2.stdout,
        "audit text output must be byte-for-byte identical"
    );

    let mismatch = corpus_fixture("t5-attested-mismatch");
    let mismatch_s = mismatch.to_str().unwrap();

    // Default audit omits wall-clock elapsed_ms for reproducibility.
    let fail_default = run_cli(&["audit", mismatch_s, "--as-of=2026-11-20"]);
    assert_eq!(fail_default.status.code(), Some(1));
    let stdout_default = String::from_utf8_lossy(&fail_default.stdout);
    assert!(stdout_default.contains("ATTESTED_RESULT_MISMATCH"));
    assert!(!stdout_default.contains("elapsed_ms="));

    // --timing opts into elapsed_ms.
    let fail_timing = run_cli(&["audit", mismatch_s, "--as-of=2026-11-20", "--timing"]);
    assert_eq!(fail_timing.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&fail_timing.stdout).contains("elapsed_ms="));

    // --no-exec skips Python execution, reports SKIPPED, and fails closed
    // with UNATTESTED_CLAIM (exit 1) when the concept claims an attested value.
    let skipped = run_cli(&["audit", mismatch_s, "--as-of=2026-11-20", "--no-exec"]);
    assert_eq!(skipped.status.code(), Some(1));
    let skipped_out = String::from_utf8_lossy(&skipped.stdout);
    assert!(skipped_out.contains("SKIPPED"), "got: {skipped_out}");
    assert!(
        skipped_out.contains("UNATTESTED_CLAIM"),
        "got: {skipped_out}"
    );

    // Bundles with zero attested claims pass cleanly under --no-exec.
    let clean_bundle = corpus_fixture("clean-team-verified");
    let clean_no_exec = run_cli(&[
        "audit",
        clean_bundle.to_str().unwrap(),
        "--as-of=2026-11-20",
        "--no-exec",
    ]);
    assert_eq!(clean_no_exec.status.code(), Some(0));

    // JSON, SARIF, GitHub formats + --output file outside bundle.
    let lapsed = corpus_fixture("t1-lapsed");
    let lapsed_s = lapsed.to_str().unwrap();

    let json_out = run_cli(&["audit", lapsed_s, "--as-of=2026-11-20", "--format=json"]);
    assert_eq!(json_out.status.code(), Some(1));
    let json_text = String::from_utf8_lossy(&json_out.stdout);
    assert!(json_text.contains("\"result\": \"FAIL\""));
    assert!(json_text.contains("\"LAPSED_VERIFICATION\""));

    let sarif_file = temp_path("audit.sarif");
    let sarif_out = run_cli(&[
        "audit",
        lapsed_s,
        "--as-of=2026-11-20",
        "--format=sarif",
        "--output",
        sarif_file.to_str().unwrap(),
    ]);
    assert_eq!(sarif_out.status.code(), Some(1));
    assert!(sarif_out.stdout.is_empty());
    let sarif_text = std::fs::read_to_string(&sarif_file).expect("read sarif output");
    let _ = std::fs::remove_file(&sarif_file);
    assert!(sarif_text.contains("\"version\": \"2.1.0\""));
    assert!(sarif_text.contains("\"ruleId\": \"LAPSED_VERIFICATION\""));

    let gh_out = run_cli(&["audit", lapsed_s, "--as-of=2026-11-20", "--format=github"]);
    assert_eq!(gh_out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&gh_out.stdout).starts_with("::error file="));
}

#[test]
fn audit_osi_command_enforces_its_gate() {
    let clean = semantic_fixture("osi-clean.yaml");
    let ok = run_cli(&["audit-osi", clean.to_str().unwrap()]);
    assert_eq!(ok.status.code(), Some(0));
    let ok_text = String::from_utf8_lossy(&ok.stdout);
    assert!(ok_text.contains("AUDIT-OSI"), "summary missing: {ok_text}");
    assert!(
        ok_text.contains("findings=0"),
        "clean model must pass: {ok_text}"
    );

    let scope = semantic_fixture("osi-metric-scope-dataset.yaml");
    let bad = run_cli(&["audit-osi", scope.to_str().unwrap()]);
    assert_eq!(bad.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&bad.stdout).contains("METRIC_SCOPE_VIOLATION"));

    let key = semantic_fixture("osi-dangling-key.yaml");
    let bad_json = run_cli(&["audit-osi", key.to_str().unwrap(), "--format", "json"]);
    assert_eq!(bad_json.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&bad_json.stdout).contains("\"DANGLING_KEY_FIELD\""));

    let missing = run_cli(&["audit-osi", "no-such-model.yaml"]);
    assert_eq!(missing.status.code(), Some(2));

    let scope_sarif = run_cli(&["audit-osi", scope.to_str().unwrap(), "--format", "sarif"]);
    assert_eq!(scope_sarif.status.code(), Some(1));
    let scope_sarif_text = String::from_utf8_lossy(&scope_sarif.stdout);
    assert!(scope_sarif_text.contains("\"version\": \"2.1.0\""));
    assert!(scope_sarif_text.contains("\"ruleId\": \"METRIC_SCOPE_VIOLATION\""));

    let scope_gh = run_cli(&["audit-osi", scope.to_str().unwrap(), "--format", "github"]);
    assert_eq!(scope_gh.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&scope_gh.stdout).contains("::error file="));
}

#[test]
fn audit_osi_mapping_command_enforces_its_gate() {
    let clean = semantic_fixture("osi-mapping-clean.yaml");
    let ok = run_cli(&["audit-osi-mapping", clean.to_str().unwrap()]);
    assert_eq!(ok.status.code(), Some(0));
    let ok_text = String::from_utf8_lossy(&ok.stdout);
    assert!(
        ok_text.contains("AUDIT-OSI-MAPPING"),
        "summary missing: {ok_text}"
    );
    assert!(
        ok_text.contains("findings=0"),
        "clean trio must pass: {ok_text}"
    );

    let defect = semantic_fixture("osi-mapping-dangling-field.yaml");
    let bad = run_cli(&["audit-osi-mapping", defect.to_str().unwrap()]);
    assert_eq!(bad.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&bad.stdout).contains("DANGLING_MAPPING_FIELD"));

    let bad_json = run_cli(&[
        "audit-osi-mapping",
        defect.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert_eq!(bad_json.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&bad_json.stdout).contains("\"DANGLING_MAPPING_FIELD\""));

    let missing = run_cli(&["audit-osi-mapping", "no-such-mapping.yaml"]);
    assert_eq!(missing.status.code(), Some(2));
}

#[test]
fn audit_osi_ontology_command_enforces_its_gate() {
    let clean = semantic_fixture("osi-ontology-clean.yaml");
    let ok = run_cli(&["audit-osi-ontology", clean.to_str().unwrap()]);
    assert_eq!(ok.status.code(), Some(0));
    let ok_text = String::from_utf8_lossy(&ok.stdout);
    assert!(
        ok_text.contains("AUDIT-OSI-ONTOLOGY"),
        "summary missing: {ok_text}"
    );
    assert!(
        ok_text.contains("findings=0"),
        "clean ontology must pass: {ok_text}"
    );

    let defect = semantic_fixture("osi-ontology-extends-cycle.yaml");
    let bad = run_cli(&["audit-osi-ontology", defect.to_str().unwrap()]);
    assert_eq!(bad.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&bad.stdout).contains("EXTENDS_CYCLE"));

    let bad_json = run_cli(&[
        "audit-osi-ontology",
        defect.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert_eq!(bad_json.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&bad_json.stdout).contains("\"EXTENDS_CYCLE\""));

    let missing = run_cli(&["audit-osi-ontology", "no-such-ontology.yaml"]);
    assert_eq!(missing.status.code(), Some(2));
}

#[test]
fn audit_attest_flags_emit_statements_and_envelopes() {
    let mismatch = corpus_fixture("t5-attested-mismatch");
    let mismatch_s = mismatch.to_str().unwrap();

    // --attest prints the bare in-toto Statement after the report;
    // the exit code stays the audit verdict's.
    let out = run_cli(&["audit", mismatch_s, "--as-of=2026-11-20", "--attest"]);
    assert_eq!(out.status.code(), Some(1));
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("\"_type\": \"https://in-toto.io/Statement/v1\""));
    assert!(text.contains("\"verdict\": \"MISMATCH\""));
    assert!(text.contains(
        "\"predicateType\": \"https://david-engelmann.github.io/perishables/attestation/v1\""
    ));

    // Byte-identical across runs: elapsed time never enters the
    // statement.
    let out2 = run_cli(&["audit", mismatch_s, "--as-of=2026-11-20", "--attest"]);
    assert_eq!(out.stdout, out2.stdout);

    // --attest-dsse takes precedence over --attest and wraps the
    // statement instead of printing it bare.
    let dsse = run_cli(&[
        "audit",
        mismatch_s,
        "--as-of=2026-11-20",
        "--attest",
        "--attest-dsse",
    ]);
    assert_eq!(dsse.status.code(), Some(1));
    let dsse_text = String::from_utf8_lossy(&dsse.stdout);
    assert!(dsse_text.contains("\"payloadType\": \"application/vnd.in-toto+json\""));
    assert!(dsse_text.contains("\"signatures\": []"));
    assert!(
        !dsse_text.contains("\"_type\""),
        "the envelope replaces the bare statement"
    );

    // A structured format on stdout refuses the attest flags,
    // because statements after the report would corrupt it.
    for format in ["json", "sarif", "github"] {
        for flag in ["--attest", "--attest-dsse"] {
            let refused = run_cli(&[
                "audit",
                mismatch_s,
                "--as-of=2026-11-20",
                &format!("--format={format}"),
                flag,
            ]);
            assert_eq!(
                refused.status.code(),
                Some(2),
                "expected exit 2 for --format {format} with {flag} on stdout"
            );
        }
    }

    // With --output the streams separate: the file holds the JSON
    // report and stdout holds exactly the statement.
    let report_file = temp_path("audit-attest.json");
    let separated = run_cli(&[
        "audit",
        mismatch_s,
        "--as-of=2026-11-20",
        "--format=json",
        "--output",
        report_file.to_str().unwrap(),
        "--attest",
    ]);
    assert_eq!(separated.status.code(), Some(1));
    let report_text = std::fs::read_to_string(&report_file).expect("read json report");
    let _ = std::fs::remove_file(&report_file);
    assert!(report_text.contains("\"result\": \"FAIL\""));
    let stdout_text = String::from_utf8_lossy(&separated.stdout);
    assert!(stdout_text.contains("\"_type\": \"https://in-toto.io/Statement/v1\""));
    assert!(!stdout_text.contains("\"result\": \"FAIL\""));

    // With --no-exec the computation still binds, so its statement
    // is emitted with SKIPPED, and the attested claim fails closed (exit 1).
    let skipped = run_cli(&[
        "audit",
        mismatch_s,
        "--as-of=2026-11-20",
        "--no-exec",
        "--attest",
    ]);
    assert_eq!(skipped.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&skipped.stdout).contains("\"verdict\": \"SKIPPED\""));
    assert!(String::from_utf8_lossy(&skipped.stdout).contains("UNATTESTED_CLAIM"));
}

#[test]
fn drift_and_corpus_commands_enforce_gates_and_manifest_integrity() {
    let clean_s = corpus_fixture("clean-healthy-chain");
    let drift_ok = run_cli(&["drift", clean_s.to_str().unwrap()]);
    assert_eq!(drift_ok.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&drift_ok.stdout).contains("DRIFT NONE"));

    let drift_bad = corpus_fixture("t9-source-drift");
    let drift_fail = run_cli(&["drift", drift_bad.to_str().unwrap(), "--format=json"]);
    assert_eq!(drift_fail.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&drift_fail.stdout).contains("\"SOURCE_DRIFT\""));

    // Real shipped corpus passes 100% in both text and JSON modes.
    let corpus_ok = run_cli(&["corpus"]);
    assert_eq!(
        corpus_ok.status.code(),
        Some(0),
        "corpus failed: {}",
        String::from_utf8_lossy(&corpus_ok.stdout)
    );
    assert!(String::from_utf8_lossy(&corpus_ok.stdout).contains("failures=0"));

    let corpus_json = run_cli(&["corpus", "--format=json"]);
    assert_eq!(corpus_json.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&corpus_json.stdout).contains("\"failures_count\": 0"));

    // Synthetic broken corpus with unlisted fixture directory must exit 2.
    let broken_root = temp_path("broken-corpus");
    let broken_fixtures = broken_root.join("fixtures");
    std::fs::create_dir_all(broken_fixtures.join("unlisted")).expect("mkdir");
    std::fs::write(
        broken_root.join("manifest.toml"),
        "corpus_version = \"0.1.0\"\nas_of = \"2026-11-20\"\n\n[[fixture]]\nname = \"other\"\ntaxonomy = \"clean\"\nexpect = \"pass\"\n",
    )
    .expect("manifest");
    let broken_run = run_cli(&["corpus", broken_fixtures.to_str().unwrap()]);
    let _ = std::fs::remove_dir_all(&broken_root);
    assert_eq!(broken_run.status.code(), Some(2));
}

#[test]
fn all_seven_semantic_ecosystems_and_unified_grade_work_end_to_end() {
    let dbt_clean = semantic_fixture("clean.json");
    let dbt_dangling = semantic_fixture("dangling.json");
    let ossie_clean = semantic_fixture("ossie-clean.yaml");
    let ossie_col = semantic_fixture("ossie-collision.json");
    let sf_lapsed = semantic_fixture("snowflake-lapsed.yaml");
    let sf_clean = semantic_fixture("snowflake-clean.yaml");
    let db_bench = semantic_fixture("databricks-benchmark.json");
    let cube_js = semantic_fixture("cube-clean.js");
    let lookml_clean = semantic_fixture("lookml-clean.lookml");
    let looker_defects = semantic_fixture("looker-defects.json");
    let atscale_dangling = semantic_fixture("atscale-dangling.json");

    let owned_cases: Vec<(Vec<&str>, i32, &str)> = vec![
        (
            vec!["grade-dbt", dbt_clean.to_str().unwrap()],
            0,
            "GRADE-DBT",
        ),
        (
            vec!["grade-dbt", dbt_dangling.to_str().unwrap()],
            1,
            "DANGLING_METRIC_REFERENCE",
        ),
        (
            vec!["grade-ossie", ossie_clean.to_str().unwrap()],
            0,
            "GRADE-OSSIE",
        ),
        (
            vec!["grade-ossie", ossie_col.to_str().unwrap()],
            1,
            "NAME_COLLISION",
        ),
        (
            vec![
                "grade-snowflake",
                "--changed-at",
                "2026-11-20",
                sf_lapsed.to_str().unwrap(),
            ],
            1,
            "LAPSED_VERIFIED_QUERY",
        ),
        (
            vec![
                "grade-snowflake",
                sf_clean.to_str().unwrap(),
                "--changed-at=1750000000",
            ],
            0,
            "GRADE-SNOWFLAKE",
        ),
        (
            vec!["grade-databricks", db_bench.to_str().unwrap()],
            1,
            "BENCHMARK_WITHOUT_ANSWER",
        ),
        (
            vec!["grade-cube", cube_js.to_str().unwrap()],
            0,
            "GRADE-CUBE",
        ),
        (
            vec!["grade-looker", lookml_clean.to_str().unwrap()],
            0,
            "GRADE-LOOKER",
        ),
        (
            vec!["grade-looker", looker_defects.to_str().unwrap()],
            1,
            "NAME_COLLISION",
        ),
        (
            vec!["grade-atscale", atscale_dangling.to_str().unwrap()],
            1,
            "DANGLING_METRIC_REFERENCE",
        ),
        // Unified grade subcommand with auto-detection and --format=json / sarif / github.
        (
            vec!["grade", cube_js.to_str().unwrap(), "--format=json"],
            0,
            "\"result\": \"PASS\"",
        ),
        (
            vec![
                "grade",
                "--ecosystem=dbt",
                dbt_dangling.to_str().unwrap(),
                "--format=sarif",
            ],
            1,
            "\"DANGLING_METRIC_REFERENCE\"",
        ),
        (
            vec![
                "grade",
                "--ecosystem",
                "atscale",
                atscale_dangling.to_str().unwrap(),
                "--format=github",
            ],
            1,
            "::error file=",
        ),
    ];

    for (args, expected_code, needle) in owned_cases {
        let out = run_cli(&args);
        assert_eq!(
            out.status.code(),
            Some(expected_code),
            "unexpected exit for {args:?}: stderr={}",
            String::from_utf8_lossy(&out.stderr)
        );
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert!(
            stdout.contains(needle),
            "expected {needle:?} in stdout for {args:?}, got:\n{stdout}"
        );
    }

    // Multi-file LookML project scope via CLI.
    let p_orders = semantic_fixture("project/orders.view.lookml");
    let p_customers = semantic_fixture("project/customers.view.lookml");
    let p_extended = semantic_fixture("project/extended.view.lookml");
    let p_sales = semantic_fixture("project/sales.model.lookml");
    let proj_out = run_cli(&[
        "grade-looker",
        p_orders.to_str().unwrap(),
        p_customers.to_str().unwrap(),
        p_extended.to_str().unwrap(),
        p_sales.to_str().unwrap(),
        "--format=github",
    ]);
    assert_eq!(proj_out.status.code(), Some(1));
    let proj_gh = String::from_utf8_lossy(&proj_out.stdout);
    assert!(proj_gh.contains("ghost_to_missing_view"), "got: {proj_gh}");
    assert!(
        proj_gh.contains("extended.view.lookml,line="),
        "expected exact extended.view.lookml + line in github annotation: {proj_gh}"
    );

    let proj_sarif = run_cli(&[
        "grade-looker",
        p_orders.to_str().unwrap(),
        p_customers.to_str().unwrap(),
        p_extended.to_str().unwrap(),
        p_sales.to_str().unwrap(),
        "--format=sarif",
    ]);
    assert_eq!(proj_sarif.status.code(), Some(1));
    let proj_sarif_text = String::from_utf8_lossy(&proj_sarif.stdout);
    assert!(
        proj_sarif_text.contains("\"startLine\": 12"),
        "expected SARIF startLine 12: {proj_sarif_text}"
    );

    // Multi-file non-LookML batch via unified `perishables grade <FILE>...`.
    let multi_clean = run_cli(&[
        "grade",
        dbt_clean.to_str().unwrap(),
        ossie_clean.to_str().unwrap(),
        "--format=json",
    ]);
    assert_eq!(multi_clean.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&multi_clean.stdout).contains("\"reports\""));

    let multi_fail = run_cli(&[
        "grade",
        dbt_clean.to_str().unwrap(),
        dbt_dangling.to_str().unwrap(),
        "--format=sarif",
    ]);
    assert_eq!(multi_fail.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&multi_fail.stdout).contains("\"DANGLING_METRIC_REFERENCE\""));
}

#[test]
fn init_and_refresh_hashes_roundtrip() {
    let root = temp_path("init-refresh");
    let _ = std::fs::remove_dir_all(&root);
    let root_str = root.to_str().expect("utf8 path");

    // 1. init requires --as-of (zero ambient clock).
    let no_clock = run_cli(&["init", root_str]);
    assert_eq!(no_clock.status.code(), Some(2));

    // 2. init scaffolds a clean bundle passing both audit and drift at as-of date.
    let init_out = run_cli(&["init", root_str, "--as-of", "2026-12-09"]);
    assert_eq!(init_out.status.code(), Some(0));

    let audit_out = run_cli(&["audit", root_str, "--as-of", "2026-12-09", "--no-exec"]);
    assert_eq!(audit_out.status.code(), Some(0));

    let check_clean = run_cli(&["refresh-hashes", root_str, "--check"]);
    assert_eq!(check_clean.status.code(), Some(0));

    // 3. Mutating source file triggers exit 1 under --check, then repairs under refresh-hashes.
    std::fs::write(
        root.join("sources/sample_orders.csv"),
        "order_id,amount_cents\n1,99900\n",
    )
    .expect("modify sample source");

    let check_dirty = run_cli(&["refresh-hashes", root_str, "--check"]);
    assert_eq!(check_dirty.status.code(), Some(1));

    let refreshed = run_cli(&["refresh-hashes", root_str]);
    assert_eq!(refreshed.status.code(), Some(0));

    let check_repaired = run_cli(&["refresh-hashes", root_str, "--check"]);
    assert_eq!(check_repaired.status.code(), Some(0));

    // 4. Execution allowlist blocks stdlib escape hatches (`import _io` and `getattr`).
    let escape_root = temp_path("ast-escape");
    let _ = std::fs::remove_dir_all(&escape_root);
    std::fs::create_dir_all(escape_root.join("concepts")).expect("mkdir concepts");
    std::fs::write(
        escape_root.join("index.md"),
        "---\nokf_version: \"0.3\"\n---\n",
    )
    .expect("write index");
    std::fs::write(
        escape_root.join("concepts/bypass.md"),
        "---\ntype: Attested Computation\nruntime: python\nclaimed_result: \"7\"\nverified:\n  by: human:alice\n  at: 2026-12-01T00:00:00Z\n---\n\n```python\nimport _io\nresult = 7\n```\n",
    )
    .expect("write bypass concept");
    let bypass_out = run_cli(&[
        "audit",
        escape_root.to_str().unwrap(),
        "--as-of",
        "2026-12-09",
    ]);
    assert_eq!(bypass_out.status.code(), Some(1));
    let bypass_text = String::from_utf8_lossy(&bypass_out.stdout);
    assert!(
        bypass_text.contains("NON_DETERMINISTIC"),
        "got: {bypass_text}"
    );
    assert!(
        bypass_text.contains("UNATTESTED_CLAIM"),
        "got: {bypass_text}"
    );

    // Allowed deterministic stdlib + frontmatter claimed_result executes and matches.
    std::fs::write(
        escape_root.join("concepts/bypass.md"),
        "---\ntype: Attested Computation\nruntime: python\nclaimed_result: \"6\"\nverified:\n  by: human:alice\n  at: 2026-12-01T00:00:00Z\n---\n\n```python\nimport math\nresult = math.factorial(3)\n```\n",
    )
    .expect("write valid math concept");
    let valid_out = run_cli(&[
        "audit",
        escape_root.to_str().unwrap(),
        "--as-of",
        "2026-12-09",
    ]);
    assert_eq!(
        valid_out.status.code(),
        Some(0),
        "expected frontmatter claimed_result + import math to pass: {}",
        String::from_utf8_lossy(&valid_out.stdout)
    );

    let _ = std::fs::remove_dir_all(&escape_root);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn empty_bundle_fails_by_default_and_passes_with_allow_empty_and_json_is_deterministic() {
    let fixture =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../corpus/fixtures/t10-empty-bundle");
    let path = fixture.to_str().expect("utf8 path");

    let fail_one = run_cli(&["audit", path, "--as-of", "2026-11-20", "--format", "json"]);
    let fail_two = run_cli(&["audit", path, "--as-of", "2026-11-20", "--format", "json"]);
    assert_eq!(fail_one.status.code(), Some(1));
    assert_eq!(fail_two.status.code(), Some(1));
    assert_eq!(
        fail_one.stdout, fail_two.stdout,
        "JSON output across repeated runs must be byte-identical"
    );
    let stdout = String::from_utf8_lossy(&fail_one.stdout);
    assert!(stdout.contains("\"schema_version\": \"1\""), "{stdout}");
    assert!(stdout.contains("\"EMPTY_BUNDLE\""), "{stdout}");

    let allow_out = run_cli(&[
        "audit",
        path,
        "--as-of",
        "2026-11-20",
        "--allow-empty",
        "--format",
        "json",
    ]);
    assert_eq!(
        allow_out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&allow_out.stdout)
    );
}

#[test]
fn multi_file_cube_project_grades_cleanly_via_cli() {
    let dir = temp_path("cube-proj");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir cube-proj");
    let f1 = dir.join("orders.yml");
    let f2 = dir.join("customers.yml");
    std::fs::write(
        &f1,
        "cubes:\n  - name: orders\n    measures:\n      - name: total\n        description: Total\n    joins:\n      - name: customers\n",
    )
    .expect("write f1");
    std::fs::write(
        &f2,
        "cubes:\n  - name: customers\n    dimensions:\n      - name: id\n        description: Customer ID\n",
    )
    .expect("write f2");

    let out = run_cli(&[
        "grade-cube",
        f1.to_str().unwrap(),
        f2.to_str().unwrap(),
        "--format",
        "json",
    ]);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
}
