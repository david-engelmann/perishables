//! Bundle scaffolding (`init`) and deterministic SHA-256 maintenance (`refresh-hashes`).

use std::fs;
use std::path::{Path, PathBuf};

use perishables_core::{AuditClock, sha256_hex};

/// One updated or drifted source hash entry discovered by [`refresh_hashes`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HashEntryUpdate {
    /// Concept file relative POSIX path (for example `concepts/revenue.md`).
    pub concept_file: String,
    /// Declared source `resource` path relative to the concept file.
    pub resource: String,
    /// Previously recorded SHA-256 value in frontmatter, if present.
    pub previous_sha256: Option<String>,
    /// Computed lowercase SHA-256 hex digest of the referenced source file.
    pub computed_sha256: String,
}

/// Summary returned by [`init_bundle`] after scaffolding a clean OKF bundle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InitReport {
    /// Created bundle root directory.
    pub root: PathBuf,
    /// Pinned RFC 3339 timestamp written into the sample concept.
    pub as_of: String,
    /// SHA-256 hex digest recorded for `sources/sample_orders.csv`.
    pub source_sha256: String,
}

/// Summary returned by [`refresh_hashes`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefreshReport {
    /// Checked source references across all concepts in the bundle.
    pub checked_sources: usize,
    /// Source references whose recorded digest differed from disk bytes.
    pub updates: Vec<HashEntryUpdate>,
}

const SAMPLE_ORDERS_CSV: &str = "order_id,amount_cents\n1,12500\n2,7500\n";

/// Scaffold a clean Open Knowledge Format bundle under `dir` with timestamps
/// pinned to `as_of` (no ambient clock reads).
///
/// # Errors
///
/// Returns an error message when `as_of` does not parse, when `dir` already
/// contains `index.md`, or when creating/writing files fails.
pub fn init_bundle(dir: &Path, as_of: &str, title: Option<&str>) -> Result<InitReport, String> {
    let clock =
        AuditClock::parse(as_of).ok_or_else(|| format!("unparseable --as-of timestamp {as_of}"))?;
    if dir.join("index.md").exists() {
        return Err(format!(
            "refusing to overwrite existing bundle at {} (index.md already exists)",
            dir.display()
        ));
    }

    let sources_dir = dir.join("sources");
    let concepts_dir = dir.join("concepts");
    fs::create_dir_all(&sources_dir)
        .map_err(|e| format!("cannot create {}: {e}", sources_dir.display()))?;
    fs::create_dir_all(&concepts_dir)
        .map_err(|e| format!("cannot create {}: {e}", concepts_dir.display()))?;

    let sample_csv_path = sources_dir.join("sample_orders.csv");
    fs::write(&sample_csv_path, SAMPLE_ORDERS_CSV)
        .map_err(|e| format!("cannot write {}: {e}", sample_csv_path.display()))?;
    let source_sha256 = sha256_hex(SAMPLE_ORDERS_CSV.as_bytes());

    let bundle_title = title.unwrap_or("Analytics Knowledge Bundle");
    let index_md = format!(
        "---\nokf_version: \"0.3\"\ntitle: {bundle_title}\n---\n\n# {bundle_title}\n\nScaffolded with pinned verification clock `{}`.\n",
        clock.to_rfc3339()
    );
    fs::write(dir.join("index.md"), index_md).map_err(|e| format!("cannot write index.md: {e}"))?;

    let stamped = clock.to_rfc3339();
    let concept_md = format!(
        "---\nid: metrics/net_revenue\ntype: Metric\nstatus: stable\ngenerated:\n  at: \"{stamped}\"\nverified:\n  - by: \"human:maintainer\"\n    at: \"{stamped}\"\nsources:\n  - id: sample_orders\n    resource: ../sources/sample_orders.csv\n    sha256: {source_sha256}\n---\n\n# Net Revenue\n\nComputed deterministically from [sample orders](../sources/sample_orders.csv)[^sample_orders].\n\n[^sample_orders]: Source extract tracked by SHA-256 hash verification.\n"
    );
    fs::write(concepts_dir.join("revenue.md"), concept_md)
        .map_err(|e| format!("cannot write concepts/revenue.md: {e}"))?;

    Ok(InitReport {
        root: dir.to_path_buf(),
        as_of: stamped,
        source_sha256,
    })
}

fn collect_markdown_sorted(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries = fs::read_dir(dir).map_err(|e| format!("cannot read {}: {e}", dir.display()))?;
    let mut paths = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| format!("dir entry error: {e}"))?;
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        let ft = entry
            .file_type()
            .map_err(|e| format!("cannot inspect file type: {e}"))?;
        if ft.is_symlink() {
            continue;
        }
        paths.push(entry.path());
    }
    paths.sort();
    for path in paths {
        if path.is_dir() {
            collect_markdown_sorted(&path, out)?;
        } else if let Some(name) = path.file_name().and_then(|n| n.to_str())
            && name.ends_with(".md")
            && name != "index.md"
            && name != "log.md"
        {
            out.push(path);
        }
    }
    Ok(())
}

fn resolve_in_bundle(concept_rel_posix: &str, resource: &str) -> Option<String> {
    let raw = resource.trim();
    if raw.is_empty() || raw.contains("://") {
        return None;
    }
    let norm = raw.replace('\\', "/");
    let combined = if let Some(stripped) = norm.strip_prefix('/') {
        stripped.to_string()
    } else {
        let parent = concept_rel_posix
            .rsplit_once('/')
            .map(|(p, _)| p)
            .unwrap_or("");
        if parent.is_empty() {
            norm
        } else {
            format!("{parent}/{norm}")
        }
    };
    let mut parts: Vec<&str> = Vec::new();
    for seg in combined.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            other => parts.push(other),
        }
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join("/"))
    }
}

fn split_frontmatter_lines(text: &str) -> Option<(Vec<String>, usize, usize)> {
    let lines: Vec<String> = text.lines().map(str::to_string).collect();
    if lines.first().map(String::as_str)?.trim() != "---" {
        return None;
    }
    let close = lines.iter().skip(1).position(|l| l.trim() == "---")? + 1;
    Some((lines, 1, close))
}

fn unquote(raw: &str) -> String {
    let t = raw.trim();
    if t.len() >= 2
        && ((t.starts_with('"') && t.ends_with('"')) || (t.starts_with('\'') && t.ends_with('\'')))
    {
        t[1..t.len() - 1].to_string()
    } else {
        t.to_string()
    }
}

/// Verify or refresh `sha256:` fields on `sources:` entries across an OKF bundle.
///
/// Scans Markdown concepts in sorted path order. With `check_only == true`, no
/// files are modified; any missing or stale digest is recorded in [`RefreshReport::updates`].
/// With `check_only == false`, modified frontmatter is rewritten cleanly in-place
/// with LF line endings.
///
/// # Errors
///
/// Returns an error description if reading `bundle_root` or writing an updated
/// concept file fails.
pub fn refresh_hashes(bundle_root: &Path, check_only: bool) -> Result<RefreshReport, String> {
    if !bundle_root.is_dir() {
        return Err(format!(
            "{} is not a bundle directory",
            bundle_root.display()
        ));
    }
    let mut md_files = Vec::new();
    collect_markdown_sorted(bundle_root, &mut md_files)?;
    md_files.sort();

    let mut checked_sources = 0usize;
    let mut updates = Vec::new();

    for md_path in md_files {
        let rel = md_path
            .strip_prefix(bundle_root)
            .unwrap_or(&md_path)
            .to_string_lossy()
            .replace('\\', "/");
        let text = fs::read_to_string(&md_path)
            .map_err(|e| format!("cannot read {}: {e}", md_path.display()))?;
        let Some((mut lines, start, mut end)) = split_frontmatter_lines(&text) else {
            continue;
        };

        let mut in_sources = false;
        let mut sources_indent = 0usize;
        let mut idx = start;
        let mut modified = false;

        while idx < end {
            let trimmed = lines[idx].trim();
            let indent = lines[idx].len() - lines[idx].trim_start().len();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                idx += 1;
                continue;
            }
            if !in_sources {
                if indent == 0 && (trimmed == "sources:" || trimmed.starts_with("sources: ")) {
                    if trimmed == "sources:" {
                        in_sources = true;
                        sources_indent = indent;
                    } else {
                        // Inline flow value (`sources: [...]` or `sources: []`): leave untouched.
                        break;
                    }
                }
                idx += 1;
                continue;
            }
            if indent <= sources_indent && !trimmed.starts_with('-') {
                break;
            }

            // Parse one source item spanning until next `- ` at list indent or block end.
            let item_start = idx;
            let mut item_end = idx + 1;
            while item_end < end {
                let next_trimmed = lines[item_end].trim();
                let next_indent = lines[item_end].len() - lines[item_end].trim_start().len();
                if !next_trimmed.is_empty()
                    && !next_trimmed.starts_with('#')
                    && next_indent <= sources_indent + 2
                    && next_trimmed.starts_with('-')
                {
                    break;
                }
                if !next_trimmed.is_empty()
                    && next_indent <= sources_indent
                    && !next_trimmed.starts_with('-')
                {
                    break;
                }
                item_end += 1;
            }

            let mut resource_val: Option<(String, usize)> = None;
            let mut sha_line_idx: Option<(usize, String, usize)> = None;
            for (pos, line) in lines.iter().enumerate().take(item_end).skip(item_start) {
                let line_indent = line.len() - line.trim_start().len();
                let after_dash = line
                    .trim_start()
                    .strip_prefix('-')
                    .unwrap_or(line.trim_start())
                    .trim_start();
                if let Some(rest) = after_dash.strip_prefix("resource:") {
                    let key_indent = if line.trim_start().starts_with('-') {
                        line_indent + 2
                    } else {
                        line_indent
                    };
                    resource_val = Some((unquote(rest), key_indent));
                } else if let Some(rest) = after_dash.strip_prefix("sha256:") {
                    let key_indent = if line.trim_start().starts_with('-') {
                        line_indent + 2
                    } else {
                        line_indent
                    };
                    sha_line_idx = Some((pos, unquote(rest), key_indent));
                }
            }

            if let Some((resource, key_indent)) = resource_val
                && let Some(resolved) = resolve_in_bundle(&rel, &resource)
            {
                let mut disk_path = bundle_root.to_path_buf();
                for seg in resolved.split('/') {
                    disk_path.push(seg);
                }
                if disk_path.is_file() {
                    let bytes = fs::read(&disk_path)
                        .map_err(|e| format!("cannot read {}: {e}", disk_path.display()))?;
                    let computed = sha256_hex(&bytes);
                    checked_sources += 1;

                    let prev = sha_line_idx.as_ref().map(|(_, s, _)| s.clone());
                    let needs_update = prev
                        .as_deref()
                        .is_none_or(|p| !p.eq_ignore_ascii_case(&computed));

                    if needs_update {
                        updates.push(HashEntryUpdate {
                            concept_file: rel.clone(),
                            resource,
                            previous_sha256: prev,
                            computed_sha256: computed.clone(),
                        });
                        if !check_only {
                            if let Some((pos, _, _)) = sha_line_idx {
                                let existing = &lines[pos];
                                if let Some(prefix_idx) = existing.find("sha256:") {
                                    lines[pos] =
                                        format!("{}sha256: {computed}", &existing[..prefix_idx]);
                                }
                            } else {
                                let pad = " ".repeat(key_indent);
                                lines.insert(item_end, format!("{pad}sha256: {computed}"));
                                end += 1;
                                modified = true;
                                idx = item_end + 1;
                                continue;
                            }
                            modified = true;
                        }
                    }
                }
            }
            idx = item_end;
        }

        if modified && !check_only {
            let mut out = lines.join("\n");
            if text.ends_with('\n') {
                out.push('\n');
            }
            fs::write(&md_path, out)
                .map_err(|e| format!("cannot write {}: {e}", md_path.display()))?;
        }
    }

    Ok(RefreshReport {
        checked_sources,
        updates,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static SEQ: AtomicU64 = AtomicU64::new(0);

    #[test]
    fn refresh_hashes_ignores_flow_sources_and_nested_sources_keys() {
        let dir = std::env::temp_dir().join(format!(
            "perishables-bundle-ops-{}-{}",
            std::process::id(),
            SEQ.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("concepts")).expect("mkdir");
        std::fs::write(dir.join("index.md"), "---\nokf_version: \"0.3\"\n---\n").expect("index");
        let md = "---\nid: metrics/flow\ntype: Metric\nparameters:\n  sources: nested_ignored\nsources: []\n---\n\nFlow-style empty sources.\n";
        std::fs::write(dir.join("concepts/flow.md"), md).expect("concept");

        let report = refresh_hashes(&dir, false).expect("refresh succeeds");
        assert_eq!(report.checked_sources, 0);
        assert!(report.updates.is_empty());
        let after = std::fs::read_to_string(dir.join("concepts/flow.md")).expect("read back");
        assert_eq!(after, md);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
