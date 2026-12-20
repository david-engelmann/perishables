//! A YAML block structure reader producing the same Json
//! values the JSON reader produces, so both feed one grading
//! model. It covers the subset semantic view YAML uses in
//! practice. Block mappings and sequences by indentation,
//! plain and quoted scalars, flow sequences of scalars, and
//! literal block scalars, which is how verified query SQL is
//! carried. It is not a general YAML implementation, and the
//! boundary is stated here rather than smoothed over. Anchors,
//! tags, and folded scalars are outside it.

use super::Json;

struct Line {
    indent: usize,
    text: String,
}

pub fn parse(text: &str) -> Result<Json, String> {
    let lines = lex(text);
    if lines.is_empty() {
        return Ok(Json::Map(Vec::new()));
    }
    let mut pos = 0;
    let value = parse_block(&lines, &mut pos, lines[0].indent)?;
    Ok(value)
}

/// Strip an unquoted YAML `#` comment from a non-block-scalar line.
/// `#` starts a comment only outside quotes and at start-of-line or
/// preceded by whitespace, preserving URL `#fragment`s and quoted `#`.
fn strip_yaml_comment(line: &str) -> &str {
    let mut quote: Option<char> = None;
    let mut escaped = false;
    let mut prev_ws = true;
    for (idx, ch) in line.char_indices() {
        match quote {
            Some('"') => {
                if escaped {
                    escaped = false;
                } else if ch == '\\' {
                    escaped = true;
                } else if ch == '"' {
                    quote = None;
                }
            }
            Some('\'') => {
                if ch == '\'' {
                    quote = None;
                }
            }
            Some(_) => {}
            None => match ch {
                '"' | '\'' => {
                    quote = Some(ch);
                    prev_ws = false;
                }
                '#' if prev_ws => return line[..idx].trim_end(),
                c => {
                    prev_ws = c == ' ' || c == '\t';
                }
            },
        }
    }
    line
}

/// Split the source into content lines, dropping blank lines and
/// comments outside block scalars while preserving `#` inside `|`
/// and `>` block scalar body lines.
fn lex(text: &str) -> Vec<Line> {
    let mut out = Vec::new();
    let mut block_scalar_indent: Option<usize> = None;
    for raw in text.lines() {
        if raw.trim().is_empty() {
            continue;
        }
        let indent = raw.len() - raw.trim_start_matches(' ').len();
        if let Some(parent_indent) = block_scalar_indent {
            if indent > parent_indent {
                out.push(Line {
                    indent,
                    text: raw.trim().to_string(),
                });
                continue;
            }
            block_scalar_indent = None;
        }
        let stripped = strip_yaml_comment(raw.trim());
        if stripped.is_empty() {
            continue;
        }
        if let Some((_, rest)) = split_entry(stripped)
            && matches!(rest, "|" | "|-" | "|+" | ">" | ">-" | ">+")
        {
            block_scalar_indent = Some(indent);
        }
        out.push(Line {
            indent,
            text: stripped.to_string(),
        });
    }
    out
}

fn parse_block(lines: &[Line], pos: &mut usize, indent: usize) -> Result<Json, String> {
    if *pos >= lines.len() {
        return Ok(Json::Null);
    }
    if lines[*pos].text.starts_with("- ") || lines[*pos].text == "-" {
        parse_list(lines, pos, indent)
    } else {
        parse_map(lines, pos, indent)
    }
}

fn parse_list(lines: &[Line], pos: &mut usize, indent: usize) -> Result<Json, String> {
    let mut items = Vec::new();
    while *pos < lines.len() && lines[*pos].indent == indent && is_list_item(&lines[*pos].text) {
        let rest = item_rest(&lines[*pos].text).to_string();
        if rest.is_empty() {
            *pos += 1;
            if *pos < lines.len() && lines[*pos].indent > indent {
                let child_indent = lines[*pos].indent;
                items.push(parse_block(lines, pos, child_indent)?);
            } else {
                items.push(Json::Null);
            }
        } else if is_map_entry(&rest) {
            // A map whose first entry rides on the dash line.
            // Rewrite the line as a map entry at a virtual
            // indent and parse the map from there.
            let virtual_indent = indent + 2;
            let mut synthetic: Vec<Line> = vec![Line {
                indent: virtual_indent,
                text: rest,
            }];
            let mut scan = *pos + 1;
            while scan < lines.len() && lines[scan].indent > indent {
                synthetic.push(Line {
                    indent: lines[scan].indent.max(virtual_indent),
                    text: lines[scan].text.clone(),
                });
                scan += 1;
            }
            let mut sub_pos = 0;
            let value = parse_map(&synthetic, &mut sub_pos, virtual_indent)?;
            items.push(value);
            *pos = scan;
        } else {
            let scalar = fold_quoted_scalar(lines, pos, indent, &rest);
            items.push(parse_scalar(&scalar)?);
            *pos += 1;
        }
    }
    Ok(Json::List(items))
}

/// Whether the quoted scalar at the start of `text` closes
/// inside it. Double-quoted scalars honor backslash escapes and
/// single-quoted scalars honor the doubled quote.
fn quoted_scalar_closes(text: &str) -> bool {
    let mut chars = text.chars().peekable();
    let Some(q) = chars.next() else { return true };
    if q != '"' && q != '\'' {
        return true;
    }
    let mut escaped = false;
    while let Some(ch) = chars.next() {
        if q == '"' {
            if escaped {
                escaped = false;
                continue;
            }
            if ch == '\\' {
                escaped = true;
                continue;
            }
            if ch == '"' {
                return true;
            }
        } else if ch == '\'' {
            if chars.peek() == Some(&'\'') {
                chars.next();
                continue;
            }
            return true;
        }
    }
    false
}

/// Fold a quoted scalar that wraps across lines. YAML folds a
/// multi-line quoted scalar by joining the lines with one space;
/// a reader that takes only the first line silently loses every
/// key after the scalar in the same map. Continuation lines are
/// the following lines more indented than the key. A scalar that
/// never closes keeps its first line alone, the historical
/// reading. `pos` indexes the line carrying `first`; it advances
/// past every consumed continuation.
fn fold_quoted_scalar(lines: &[Line], pos: &mut usize, indent: usize, first: &str) -> String {
    let mut scalar = first.to_string();
    if !(scalar.starts_with('"') || scalar.starts_with('\'')) || quoted_scalar_closes(&scalar) {
        return scalar;
    }
    while *pos + 1 < lines.len() && lines[*pos + 1].indent > indent {
        scalar.push(' ');
        scalar.push_str(&lines[*pos + 1].text);
        *pos += 1;
        if quoted_scalar_closes(&scalar) {
            break;
        }
    }
    scalar
}

fn parse_map(lines: &[Line], pos: &mut usize, indent: usize) -> Result<Json, String> {
    let mut entries: Vec<(String, Json)> = Vec::new();
    while *pos < lines.len() && lines[*pos].indent == indent && !is_list_item(&lines[*pos].text) {
        let text = lines[*pos].text.clone();
        let Some((key, rest)) = split_entry(&text) else {
            return Err(format!("expected a mapping entry, got {text}"));
        };
        let key = unquote(key.trim());
        if rest.is_empty() {
            *pos += 1;
            if *pos < lines.len() && lines[*pos].indent > indent {
                let child_indent = lines[*pos].indent;
                let value = parse_block(lines, pos, child_indent)?;
                entries.push((key, value));
            } else if *pos < lines.len()
                && lines[*pos].indent == indent
                && is_list_item(&lines[*pos].text)
            {
                // An indentless sequence: YAML allows a key's block
                // sequence to sit at the key's own indentation.
                let value = parse_list(lines, pos, indent)?;
                entries.push((key, value));
            } else {
                entries.push((key, Json::Null));
            }
        } else if rest == "|" || rest == "|-" || rest == ">" || rest == ">-" {
            let value = block_scalar(lines, pos, indent, rest.starts_with('>'));
            entries.push((key, Json::Str(value)));
        } else {
            let scalar = fold_quoted_scalar(lines, pos, indent, rest);
            let value = parse_scalar(&scalar)?;
            entries.push((key, value));
            *pos += 1;
        }
    }
    Ok(Json::Map(entries))
}

/// Consume a literal or folded block scalar. The lines of the
/// scalar are the following lines more indented than the key.
/// Folding joins lines with spaces, literal keeps newlines.
/// Lexing has already trimmed each line and dropped blank
/// lines, so a block scalar survives in shape rather than
/// byte for byte. This slice carries SQL as a stated fact and
/// never executes it, so the loss is accepted and stated.
fn block_scalar(lines: &[Line], pos: &mut usize, indent: usize, folded: bool) -> String {
    *pos += 1;
    let mut parts = Vec::new();
    while *pos < lines.len() && lines[*pos].indent > indent {
        parts.push(lines[*pos].text.clone());
        *pos += 1;
    }
    if folded {
        parts.join(" ")
    } else {
        parts.join("\n")
    }
}

fn parse_scalar(text: &str) -> Result<Json, String> {
    let text = text.trim();
    if text.starts_with('[') && text.ends_with(']') {
        let inner = &text[1..text.len() - 1];
        if inner.trim().is_empty() {
            return Ok(Json::List(Vec::new()));
        }
        let items = inner
            .split(',')
            .map(|part| Json::Str(unquote(part.trim())))
            .collect();
        return Ok(Json::List(items));
    }
    if text.starts_with('{') && text.ends_with('}') {
        // A one line flow mapping, split on top level commas.
        let inner = &text[1..text.len() - 1];
        let mut entries = Vec::new();
        if !inner.trim().is_empty() {
            for part in inner.split(',') {
                let Some((k, v)) = split_entry(part.trim()) else {
                    return Err(format!("bad flow mapping entry {part}"));
                };
                entries.push((unquote(k.trim()), Json::Str(unquote(v.trim()))));
            }
        }
        return Ok(Json::Map(entries));
    }
    if is_integer(text) {
        return Ok(Json::Number(text.to_string()));
    }
    Ok(Json::Str(unquote(text)))
}

fn is_list_item(text: &str) -> bool {
    text == "-" || text.starts_with("- ")
}

fn item_rest(text: &str) -> &str {
    if text == "-" {
        ""
    } else {
        text[2..].trim_start()
    }
}

/// A mapping entry is a key, a colon, then a space or the end
/// of the line. A colon inside a plain scalar, as in a URL or
/// a time, is not followed by a space and does not split.
fn is_map_entry(text: &str) -> bool {
    split_entry(text).is_some()
}

fn split_entry(text: &str) -> Option<(&str, &str)> {
    if let Some(idx) = text.find(": ") {
        Some((&text[..idx], text[idx + 2..].trim_start()))
    } else if let Some(stripped) = text.strip_suffix(':') {
        Some((stripped, ""))
    } else {
        None
    }
}

fn is_integer(text: &str) -> bool {
    let digits = text.strip_prefix('-').unwrap_or(text);
    !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit())
}

fn unquote(text: &str) -> String {
    let text = text.trim();
    if text.len() >= 2 && text.starts_with('"') && text.ends_with('"') {
        text[1..text.len() - 1]
            .replace("\\\"", "\"")
            .replace("\\\\", "\\")
    } else if text.len() >= 2 && text.starts_with('\'') && text.ends_with('\'') {
        text[1..text.len() - 1].replace("''", "'")
    } else {
        text.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_semantic_view_shape() {
        let text = "name: sales\ntables:\n  - name: orders\n    synonyms: [orders_data, order_facts]\n    facts:\n      - name: revenue\n        expr: amount\nverified_queries:\n  - name: q1\n    verified_at: 1760000000\n    sql: |\n      SELECT 1\n";
        let value = parse(text).expect("parses");
        assert_eq!(value.get("name").and_then(Json::as_str), Some("sales"));
        let tables = value.get("tables").and_then(Json::as_list).expect("tables");
        assert_eq!(tables.len(), 1);
        assert_eq!(
            tables[0].get("synonyms").map(|s| s.as_str_list()),
            Some(vec!["orders_data".to_string(), "order_facts".to_string()])
        );
        let queries = value
            .get("verified_queries")
            .and_then(Json::as_list)
            .expect("queries");
        assert_eq!(
            queries[0].get("verified_at"),
            Some(&Json::Number("1760000000".to_string()))
        );
        assert_eq!(
            queries[0].get("sql").and_then(Json::as_str),
            Some("SELECT 1")
        );
    }

    #[test]
    fn wrapped_quoted_scalars_fold_and_later_keys_survive() {
        // A quoted scalar may wrap across lines; the fold joins
        // the lines with one space and every key after the scalar
        // in the same map survives. The flights example's ROUTE
        // dataset is the real-world shape.
        let text = "name: model\ndatasets:\n- name: ROUTE\n  description: \"Represents one or more flights between a pair of departure\n    arrival airports.\"\n  fields:\n  - name: id\n";
        let value = parse(text).expect("parses");
        let datasets = value
            .get("datasets")
            .and_then(Json::as_list)
            .expect("datasets");
        assert_eq!(datasets.len(), 1);
        assert_eq!(
            datasets[0].get("description").and_then(Json::as_str),
            Some("Represents one or more flights between a pair of departure arrival airports.")
        );
        let fields = datasets[0]
            .get("fields")
            .and_then(Json::as_list)
            .expect("fields survive the wrapped description");
        assert_eq!(fields.len(), 1);
        assert_eq!(fields[0].get("name").and_then(Json::as_str), Some("id"));
    }

    #[test]
    fn wrapped_single_quoted_scalars_fold_too() {
        let text = "name: 'a long\n  name'\nversion: 1\n";
        let value = parse(text).expect("parses");
        assert_eq!(
            value.get("name").and_then(Json::as_str),
            Some("a long name")
        );
        assert_eq!(value.get("version"), Some(&Json::Number("1".to_string())));
    }

    #[test]
    fn indentless_sequences_belong_to_their_key() {
        // YAML allows a key's block sequence at the key's own
        // indentation; the project's flights example uses it.
        let text = "name: flights\ndatasets:\n- name: runway\n  fields:\n  - name: code\n";
        let value = parse(text).expect("parses");
        let datasets = value
            .get("datasets")
            .and_then(Json::as_list)
            .expect("datasets");
        assert_eq!(datasets.len(), 1);
        assert_eq!(
            datasets[0].get("name").and_then(Json::as_str),
            Some("runway")
        );
        let fields = datasets[0]
            .get("fields")
            .and_then(Json::as_list)
            .expect("fields");
        assert_eq!(fields.len(), 1);
    }

    #[test]
    fn plain_scalars_with_colons_survive() {
        let value = parse("expr: \"a: b\"\nurl: https://example.com/x\n").expect("parses");
        assert_eq!(value.get("expr").and_then(Json::as_str), Some("a: b"));
        assert_eq!(
            value.get("url").and_then(Json::as_str),
            Some("https://example.com/x")
        );
    }

    #[test]
    fn inline_comments_strip_on_headers_and_scalars_while_block_scalars_keep_hashes() {
        let text = "name: sales # view comment\ntables: # header comment\n  - name: \"ord#ers\" # inline\n    url: https://example.com/a#frag # url comment\nverified_queries:\n  - name: q1\n    verified_at: 1750000000 # epoch\n    sql: | # sql header comment\n      SELECT 1 -- keep # hash inside sql\n";
        let value = parse(text).expect("parses");
        assert_eq!(value.get("name").and_then(Json::as_str), Some("sales"));
        let tables = value.get("tables").and_then(Json::as_list).expect("tables");
        assert_eq!(
            tables[0].get("name").and_then(Json::as_str),
            Some("ord#ers")
        );
        assert_eq!(
            tables[0].get("url").and_then(Json::as_str),
            Some("https://example.com/a#frag")
        );
        let queries = value
            .get("verified_queries")
            .and_then(Json::as_list)
            .expect("queries");
        assert_eq!(
            queries[0].get("verified_at"),
            Some(&Json::Number("1750000000".to_string()))
        );
        assert_eq!(
            queries[0].get("sql").and_then(Json::as_str),
            Some("SELECT 1 -- keep # hash inside sql")
        );
    }
}
