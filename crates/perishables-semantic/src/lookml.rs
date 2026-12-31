//! The native LookML reader, implementing the specification at
//! `docs/LOOKML.md`. A scanner and block-tree parser for the stated
//! grammar subset, followed by normalization onto [`Definition`].
//! Files outside the subset return reader errors rather than partial
//! grades.
//!
//! The mapping follows the API reader where the two describe
//! the same things, so a model grades the same from its
//! files and from the API document. Views are models,
//! dimensions are items, synonyms are alias claims, explore
//! joins are relationships. A LookML measure is an
//! aggregation over fields, so it maps to a metric whose
//! measure references are the field references inside its
//! SQL, the dollar brace form with the TABLE pseudo
//! reference excluded. Slice 2 adds project scope. Files
//! merge, extends inherits fields and grades as a structural
//! reference, dotted cross view references resolve against
//! the project's qualified field set, and include patterns
//! match against the provided file paths.

use super::{Alias, Definition, Dimension, Metric, Relationship};

/// One parsed block or property in a LookML file. The tree
/// is the reader's public intermediate, as the design
/// record states, so a later slice can grade surfaces the
/// mapping does not consume, sets and parameters among
/// them, without reparsing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item {
    /// A `key: value` property entry.
    Prop(String, Value),
    /// A named or unnamed block (`kind: [name] { ... }`).
    Block(String, Option<String>, Vec<Item>),
}

/// A property value in the tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    /// A bareword or quoted scalar value.
    Single(String),
    /// A bracketed list of barewords or strings.
    List(Vec<String>),
    /// A raw SQL or HTML chunk terminated by `;;`.
    Sql(String),
}

/// Parse one LookML file into its block tree, the public
/// intermediate the design record promises.
pub fn parse_tree(text: &str) -> Result<Vec<Item>, String> {
    parse_spanned(text).map(|items| items.into_iter().map(SpannedItem::into_item).collect())
}

/// Parse one LookML file's text into the grading model.
pub fn read_lookml_definition(text: &str) -> Result<Definition, String> {
    read_lookml_project(&[("inline.lookml".to_string(), text.to_string())])
}

/// Parse a whole LookML project, as path and text pairs,
/// into the grading model. Slice 2 of the design record.
/// Views and explores merge across files, extends inherit,
/// dotted cross view references resolve against the
/// project's qualified field set, and include patterns are
/// matched against the provided paths.
pub fn read_lookml_project(files: &[(String, String)]) -> Result<Definition, String> {
    let mut views: Vec<ViewData> = Vec::new();
    let mut explores: Vec<(String, String, Vec<SpannedItem>)> = Vec::new();
    let mut includes: Vec<String> = Vec::new();
    for (path, text) in files {
        for item in parse_spanned(text)? {
            match item {
                SpannedItem::Block(kind, Some(raw_name), children, _line) if kind == "view" => {
                    let is_refinement = raw_name.starts_with('+');
                    let base_name = raw_name.trim_start_matches('+').to_string();
                    if is_refinement
                        && let Some(existing) = views.iter_mut().find(|v| v.name == base_name)
                    {
                        collect_view_into(&children, &base_name, path, existing);
                    } else {
                        let mut data = ViewData::new(base_name.clone());
                        collect_view_into(&children, &base_name, path, &mut data);
                        views.push(data);
                    }
                }
                SpannedItem::Block(kind, Some(raw_name), children, _line) if kind == "explore" => {
                    let is_refinement = raw_name.starts_with('+');
                    let base_name = raw_name.trim_start_matches('+').to_string();
                    if is_refinement
                        && let Some(existing) =
                            explores.iter_mut().find(|(n, _, _)| n == &base_name)
                    {
                        existing.2.extend(children);
                    } else {
                        explores.push((base_name, path.clone(), children));
                    }
                }
                SpannedItem::Prop(key, SpannedValue::Single(pattern), _line)
                    if key == "include" =>
                {
                    includes.push(pattern);
                }
                _ => {}
            }
        }
    }
    let mut def = Definition::default();
    let paths: Vec<&str> = files.iter().map(|(p, _)| p.as_str()).collect();
    for pattern in &includes {
        if !paths.iter().any(|p| include_matches(pattern, p)) {
            def.unmatched_includes.push(pattern.clone());
        }
    }
    resolve_extends(&mut views, &mut def);
    for view in &views {
        def.model_names.push(view.name.clone());
        for dim in &view.dimensions {
            def.qualified_fields
                .push(format!("{}.{}", view.name, dim.name));
            def.dimensions.push(dim.clone());
        }
        for metric in &view.metrics {
            def.qualified_fields
                .push(format!("{}.{}", view.name, metric.name));
            def.metrics.push(metric.clone());
        }
        for extra in &view.extra_fields {
            def.qualified_fields
                .push(format!("{}.{}", view.name, extra));
        }
        def.aliases.extend(view.aliases.iter().cloned());
    }
    for (name, path, children) in &explores {
        collect_explore(children, name, path, &views, &mut def);
    }
    Ok(def)
}

/// One view's own fields, before extends inheritance.
struct ViewData {
    name: String,
    dimensions: Vec<Dimension>,
    metrics: Vec<Metric>,
    extra_fields: Vec<String>,
    aliases: Vec<Alias>,
    extends: Vec<String>,
    extends_loc: Option<(String, u32)>,
}

impl ViewData {
    fn new(name: String) -> Self {
        Self {
            name,
            dimensions: Vec::new(),
            metrics: Vec::new(),
            extra_fields: Vec::new(),
            aliases: Vec::new(),
            extends: Vec::new(),
            extends_loc: None,
        }
    }
}

fn collect_view_into(children: &[SpannedItem], view: &str, file: &str, data: &mut ViewData) {
    for item in children {
        if let SpannedItem::Prop(k, SpannedValue::List(parents), line) = item
            && k == "extends"
        {
            data.extends.extend(parents.iter().cloned());
            data.extends_loc
                .get_or_insert_with(|| (file.to_string(), *line));
        }
    }
    for item in children {
        match item {
            SpannedItem::Block(kind, Some(name), fields, line)
                if kind == "dimension" || kind == "dimension_group" =>
            {
                push_aliases(
                    fields,
                    &format!("dimension {view}.{name}"),
                    &mut data.aliases,
                );
                let mut dim_refs = match prop_spanned(fields, "sql") {
                    Some(SpannedValue::Sql(sql)) => extract_refs(sql),
                    _ => Vec::new(),
                };
                dim_refs.sort();
                dim_refs.dedup();
                if kind == "dimension_group" {
                    let tfs: Vec<String> = match prop_spanned(fields, "timeframes") {
                        Some(SpannedValue::List(list)) => list.clone(),
                        _ if matches!(
                            prop_spanned_str(fields, "type").as_deref(),
                            None | Some("time")
                        ) =>
                        {
                            vec![
                                "raw".into(),
                                "time".into(),
                                "date".into(),
                                "week".into(),
                                "month".into(),
                                "quarter".into(),
                                "year".into(),
                            ]
                        }
                        _ => Vec::new(),
                    };
                    for tf in tfs {
                        data.extra_fields.push(format!("{name}_{tf}"));
                    }
                }
                data.dimensions.push(Dimension {
                    name: name.clone(),
                    label: prop_spanned_str(fields, "label"),
                    description: prop_spanned_str(fields, "description"),
                    model: view.to_string(),
                    refs: dim_refs,
                    file: Some(file.to_string()),
                    line: Some(*line),
                });
            }
            SpannedItem::Block(kind, Some(name), fields, line) if kind == "measure" => {
                push_aliases(fields, &format!("measure {view}.{name}"), &mut data.aliases);
                let mut refs = match prop_spanned(fields, "sql") {
                    Some(SpannedValue::Sql(sql)) => extract_refs(sql),
                    _ => Vec::new(),
                };
                refs.sort();
                refs.dedup();
                data.metrics.push(Metric {
                    name: name.clone(),
                    label: prop_spanned_str(fields, "label"),
                    description: prop_spanned_str(fields, "description"),
                    kind: "lookml_measure".to_string(),
                    measure_refs: refs,
                    metric_refs: Vec::new(),
                    model: Some(view.to_string()),
                    file: Some(file.to_string()),
                    line: Some(*line),
                });
            }
            SpannedItem::Block(kind, Some(name), _, _)
                if kind == "parameter" || kind == "filter" =>
            {
                data.extra_fields.push(name.clone());
            }
            _ => {}
        }
    }
}

/// Extends is a declared structural reference between
/// views, so it enters as a relationship and the existing
/// family grades a missing parent. Inheritance then merges
/// each parent's fields into the child, the child's own
/// fields winning on a name clash, over as many passes as
/// the chain needs.
fn resolve_extends(views: &mut [ViewData], def: &mut Definition) {
    for view in views.iter() {
        let (file, line) = match &view.extends_loc {
            Some((f, l)) => (Some(f.clone()), Some(*l)),
            None => (None, None),
        };
        for parent in &view.extends {
            def.relationships.push(Relationship {
                name: format!("{}_to_{parent}", view.name),
                left_table: view.name.clone(),
                right_table: parent.clone(),
                file: file.clone(),
                line,
            });
        }
    }
    for _ in 0..views.len() {
        let mut changed = false;
        for i in 0..views.len() {
            let parents = views[i].extends.clone();
            for parent in parents {
                let Some(parent_data) = views.iter().find(|v| v.name == parent) else {
                    continue;
                };
                // Collect only the fields the child lacks,
                // under shared borrows, then extend once. The
                // whole parent vectors are not cloned per pass.
                let missing_dims: Vec<Dimension> = parent_data
                    .dimensions
                    .iter()
                    .filter(|d| !views[i].dimensions.iter().any(|c| c.name == d.name))
                    .cloned()
                    .collect();
                let missing_metrics: Vec<Metric> = parent_data
                    .metrics
                    .iter()
                    .filter(|m| !views[i].metrics.iter().any(|c| c.name == m.name))
                    .cloned()
                    .collect();
                let missing_extras: Vec<String> = parent_data
                    .extra_fields
                    .iter()
                    .filter(|e| !views[i].extra_fields.iter().any(|c| c == *e))
                    .cloned()
                    .collect();
                if !missing_dims.is_empty()
                    || !missing_metrics.is_empty()
                    || !missing_extras.is_empty()
                {
                    // An inherited field keeps its home view as
                    // its model. It is the parent's field made
                    // addressable through the child, which the
                    // qualified field set records, not a second
                    // competing claim by the child.
                    views[i].dimensions.extend(missing_dims);
                    views[i].metrics.extend(missing_metrics);
                    views[i].extra_fields.extend(missing_extras);
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
}

fn normalize_lookml_path(raw: &str) -> String {
    let mut s = raw.replace('\\', "/");
    loop {
        if let Some(rest) = s.strip_prefix("./") {
            s = rest.to_string();
        } else if let Some(rest) = s.strip_prefix('/') {
            s = rest.to_string();
        } else {
            break;
        }
    }
    // Collapse runs of 3+ stars down to `**` so glob states stay minimal.
    while s.contains("***") {
        s = s.replace("***", "**");
    }
    s
}

/// Match a glob pattern against a path as a reachability
/// walk over (pattern index, text index) states. Every
/// transition advances at least one index, so the state graph
/// is acyclic. The walk is iterative with an explicit stack
/// and a visited set, where a recursive matcher recursed once
/// per state along a path and a crafted pattern of `**/`
/// repetitions overflowed the stack. The visited set does the
/// work the recursive form's failure memo did.
fn glob_match(pat: &[u8], text: &[u8]) -> bool {
    let mut visited = std::collections::BTreeSet::new();
    let mut stack = vec![(0usize, 0usize)];
    while let Some((pi, ti)) = stack.pop() {
        if pi == pat.len() {
            if ti == text.len() {
                return true;
            }
            continue;
        }
        if !visited.insert((pi, ti)) {
            continue;
        }
        if pat[pi..].starts_with(b"**/") {
            stack.push((pi + 3, ti));
            if let Some(off) = text[ti..].iter().position(|&b| b == b'/') {
                stack.push((pi, ti + off + 1));
            }
        } else if pat[pi..].starts_with(b"**") {
            stack.push((pi + 2, ti));
            if ti < text.len() {
                stack.push((pi, ti + 1));
            }
        } else if pat[pi] == b'*' {
            stack.push((pi + 1, ti));
            if ti < text.len() && text[ti] != b'/' {
                stack.push((pi, ti + 1));
            }
        } else if ti < text.len() && pat[pi] == text[ti] {
            stack.push((pi + 1, ti + 1));
        }
    }
    false
}

/// Match a LookML `include` glob against a project file path,
/// supporting Windows backslashes, leading `./` or `/`, single-segment
/// `*` wildcards, recursive `**` / `**/` directory globs, and
/// unslashed filename globs (`*.view.lookml`).
fn include_matches(pattern: &str, path: &str) -> bool {
    let pat = normalize_lookml_path(pattern);
    let p = normalize_lookml_path(path);
    if glob_match(pat.as_bytes(), p.as_bytes()) {
        return true;
    }
    if !pat.contains('/')
        && let Some((_, base)) = p.rsplit_once('/')
    {
        return glob_match(pat.as_bytes(), base.as_bytes());
    }
    false
}

fn collect_explore(
    children: &[SpannedItem],
    explore: &str,
    file: &str,
    views: &[ViewData],
    def: &mut Definition,
) {
    let base = children
        .iter()
        .find_map(|item| match item {
            SpannedItem::Prop(key, SpannedValue::Single(v), _) if key == "view_name" => {
                Some(v.clone())
            }
            _ => None,
        })
        .unwrap_or_else(|| explore.to_string());
    for item in children {
        if let SpannedItem::Block(kind, Some(name), fields, line) = item
            && kind == "join"
        {
            let target = prop_spanned_str(fields, "from").unwrap_or_else(|| name.clone());
            if target != *name
                && let Some(src) = views.iter().find(|v| v.name == target)
            {
                for dim in &src.dimensions {
                    def.qualified_fields.push(format!("{name}.{}", dim.name));
                }
                for m in &src.metrics {
                    def.qualified_fields.push(format!("{name}.{}", m.name));
                }
                for extra in &src.extra_fields {
                    def.qualified_fields.push(format!("{name}.{extra}"));
                }
            }
            def.relationships.push(Relationship {
                name: format!("{base}_to_{name}"),
                left_table: base.clone(),
                right_table: target,
                file: Some(file.to_string()),
                line: Some(*line),
            });
        }
    }
}

fn push_aliases(fields: &[SpannedItem], owner: &str, aliases: &mut Vec<Alias>) {
    if let Some(SpannedValue::List(terms)) = prop_spanned(fields, "synonyms") {
        for term in terms {
            aliases.push(Alias {
                term: term.clone(),
                owner: owner.to_string(),
            });
        }
    }
}

fn prop_spanned<'a>(fields: &'a [SpannedItem], key: &str) -> Option<&'a SpannedValue> {
    fields.iter().find_map(|item| match item {
        SpannedItem::Prop(k, v, _) if k == key => Some(v),
        _ => None,
    })
}

fn prop_spanned_str(fields: &[SpannedItem], key: &str) -> Option<String> {
    match prop_spanned(fields, key) {
        Some(SpannedValue::Single(s)) => Some(s.clone()),
        _ => None,
    }
}

enum SpannedValue {
    Single(String),
    List(Vec<String>),
    Sql(String),
}

enum SpannedItem {
    Prop(String, SpannedValue, u32),
    Block(String, Option<String>, Vec<SpannedItem>, u32),
}

impl SpannedItem {
    fn into_item(self) -> Item {
        match self {
            Self::Prop(k, v, _) => Item::Prop(
                k,
                match v {
                    SpannedValue::Single(s) => Value::Single(s),
                    SpannedValue::List(l) => Value::List(l),
                    SpannedValue::Sql(s) => Value::Sql(s),
                },
            ),
            Self::Block(k, n, c, _) => {
                Item::Block(k, n, c.into_iter().map(Self::into_item).collect())
            }
        }
    }
}

#[cfg(test)]
fn prop<'a>(fields: &'a [Item], key: &str) -> Option<&'a Value> {
    fields.iter().find_map(|item| match item {
        Item::Prop(k, v) if k == key => Some(v),
        _ => None,
    })
}

/// Field references inside a SQL chunk, the dollar brace
/// form. Unqualified names are fields of the carrying view.
/// Dotted names are cross view references, carried whole and
/// resolved against the project's qualified field set. The
/// TABLE pseudo reference is Looker's own and claims
/// nothing.
fn extract_refs(sql: &str) -> Vec<String> {
    let mut refs = Vec::new();
    let mut rest = sql;
    while let Some(start) = rest.find("${") {
        let after = &rest[start + 2..];
        let Some(end) = after.find('}') else { break };
        let name = after[..end].trim();
        if !name.is_empty() && name != "TABLE" && !name.starts_with("TABLE.") {
            refs.push(name.to_string());
        }
        rest = &after[end + 1..];
    }
    refs
}

// The scanner and tree parser. The scanner is character
// based and the parser drives it, because SQL chunks are
// raw text up to their double semicolon terminator and only
// the parser knows when one starts, by property key.

struct Scanner<'a> {
    chars: std::iter::Peekable<std::str::Chars<'a>>,
    line: u32,
}

impl<'a> Scanner<'a> {
    fn new(text: &'a str) -> Self {
        Scanner {
            chars: text.chars().peekable(),
            line: 1,
        }
    }

    fn take(&mut self) -> Option<char> {
        let c = self.chars.next()?;
        if c == '\n' {
            self.line = self.line.saturating_add(1);
        }
        Some(c)
    }

    fn skip_space_and_comments(&mut self) {
        loop {
            while matches!(self.chars.peek(), Some(c) if c.is_whitespace()) {
                self.take();
            }
            if self.chars.peek() == Some(&'#') {
                while let Some(c) = self.take() {
                    if c == '\n' {
                        break;
                    }
                }
            } else {
                break;
            }
        }
    }

    fn peek_non_space(&mut self) -> Option<char> {
        self.skip_space_and_comments();
        self.chars.peek().copied()
    }

    /// A bareword runs over identifier characters, dots
    /// included, so qualified names and leading `+` refinements stay whole.
    fn bareword(&mut self) -> String {
        let mut out = String::new();
        while let Some(c) = self.chars.peek().copied() {
            if c.is_alphanumeric()
                || matches!(c, '_' | '.' | '-' | '/')
                || (c == '+' && out.is_empty())
            {
                out.push(c);
                self.take();
            } else {
                break;
            }
        }
        out
    }

    fn quoted(&mut self) -> Result<String, String> {
        // The opening quote is current.
        self.take();
        let mut out = String::new();
        while let Some(c) = self.take() {
            match c {
                '"' => return Ok(out),
                '\\' => {
                    if let Some(next) = self.take() {
                        out.push(next);
                    } else {
                        return Err("unterminated string".to_string());
                    }
                }
                _ => out.push(c),
            }
        }
        Err("unterminated string".to_string())
    }

    /// Raw text up to the double semicolon terminator, which
    /// is consumed. Comments inside a SQL chunk are SQL, not
    /// LookML comments, and survive.
    fn sql_chunk(&mut self) -> Result<String, String> {
        let mut out = String::new();
        let mut prev = '\0';
        while let Some(c) = self.take() {
            if c == ';' && prev == ';' {
                out.pop();
                return Ok(out.trim().to_string());
            }
            prev = c;
            out.push(c);
        }
        Err("unterminated sql chunk, no ;; terminator".to_string())
    }
}

/// SQL carrying property keys. A key starting with sql, plus
/// html and expression, carries a raw chunk. Everything else is a token
/// value.
fn is_sql_key(key: &str) -> bool {
    key.starts_with("sql") || key == "html" || key == "expression"
}

#[cfg(test)]
fn parse_file(text: &str) -> Result<Vec<Item>, String> {
    parse_tree(text)
}

fn parse_spanned(text: &str) -> Result<Vec<SpannedItem>, String> {
    let mut scanner = Scanner::new(text);
    parse_items(&mut scanner, true, 0)
}

/// The deepest block nesting the reader will descend. Past
/// the bound the file is a reader error, so a crafted model
/// cannot overflow the stack. The bound matches the
/// workspace's other parser bounds.
const MAX_BLOCK_DEPTH: usize = 256;

fn parse_items(scanner: &mut Scanner, top: bool, depth: usize) -> Result<Vec<SpannedItem>, String> {
    if depth > MAX_BLOCK_DEPTH {
        return Err(format!("blocks nest deeper than {MAX_BLOCK_DEPTH} levels"));
    }
    let mut items = Vec::new();
    loop {
        match scanner.peek_non_space() {
            None => {
                if top {
                    return Ok(items);
                }
                return Err("unexpected end of file inside a block".to_string());
            }
            Some('}') => {
                if top {
                    return Err("unmatched closing brace".to_string());
                }
                scanner.take();
                return Ok(items);
            }
            Some(_) => {}
        }
        let item_line = scanner.line;
        let key = scanner.bareword();
        if key.is_empty() {
            return Err("expected a name".to_string());
        }
        if scanner.peek_non_space() != Some(':') {
            return Err(format!("expected : after {key}"));
        }
        scanner.take();
        if is_sql_key(&key) {
            let sql = scanner.sql_chunk()?;
            items.push(SpannedItem::Prop(key, SpannedValue::Sql(sql), item_line));
            continue;
        }
        match scanner.peek_non_space() {
            Some('{') => {
                scanner.take();
                let children = parse_items(scanner, false, depth + 1)?;
                items.push(SpannedItem::Block(key, None, children, item_line));
            }
            Some('"') => {
                let value = scanner.quoted()?;
                if scanner.peek_non_space() == Some('{') {
                    scanner.take();
                    let children = parse_items(scanner, false, depth + 1)?;
                    items.push(SpannedItem::Block(key, Some(value), children, item_line));
                } else {
                    items.push(SpannedItem::Prop(
                        key,
                        SpannedValue::Single(value),
                        item_line,
                    ));
                }
            }
            Some('[') => {
                scanner.take();
                let list = parse_list(scanner)?;
                items.push(SpannedItem::Prop(key, SpannedValue::List(list), item_line));
            }
            Some(_) => {
                let word = scanner.bareword();
                if word.is_empty() {
                    return Err(format!("expected a value after {key}:"));
                }
                if scanner.peek_non_space() == Some('{') {
                    scanner.take();
                    let children = parse_items(scanner, false, depth + 1)?;
                    items.push(SpannedItem::Block(key, Some(word), children, item_line));
                } else {
                    items.push(SpannedItem::Prop(
                        key,
                        SpannedValue::Single(word),
                        item_line,
                    ));
                }
            }
            None => return Err(format!("unexpected end of file after {key}:")),
        }
    }
}

fn parse_list(scanner: &mut Scanner) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    loop {
        match scanner.peek_non_space() {
            Some(']') => {
                scanner.take();
                return Ok(out);
            }
            Some('"') => {
                out.push(scanner.quoted()?);
            }
            Some(',') => {
                scanner.take();
            }
            Some(_) => {
                let word = scanner.bareword();
                if word.is_empty() {
                    return Err("bad list entry".to_string());
                }
                if scanner.peek_non_space() == Some(':') {
                    scanner.take();
                    let val = match scanner.peek_non_space() {
                        Some('"') => scanner.quoted()?,
                        Some(_) => scanner.bareword(),
                        None => return Err("unterminated list".to_string()),
                    };
                    out.push(format!("{word}:{val}"));
                } else {
                    out.push(word);
                }
            }
            None => return Err("unterminated list".to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crafted_include_patterns_return_rather_than_abort() {
        // The recursive matcher this replaces overflowed the
        // stack between 20,000 and 100,000 `**/` repetitions.
        // The iterative matcher returns at 100,000.
        let monster = format!("{}*.view.lookml", "**/".repeat(100_000));
        assert!(include_matches(&monster, "a/b/c.view.lookml"));
        assert!(!include_matches(&monster, "a/b/c.model.lookml"));
        assert!(include_matches("**/*.view.lookml", "a/b/c.view.lookml"));
        assert!(include_matches("*.view.lookml", "a/b/c.view.lookml"));
        assert!(!include_matches("*.view.lookml", "a/b/c.model.lookml"));
        assert!(include_matches("**/c.view.lookml", "a/b/c.view.lookml"));
        assert!(!include_matches("**/d.view.lookml", "a/b/c.view.lookml"));
    }

    #[test]
    fn deeply_nested_blocks_are_a_reader_error() {
        let deep = format!("{}x: 1{}", "view: v { ".repeat(300), " }".repeat(300));
        let err = parse_file(&deep).expect_err("deep block nesting must be refused");
        assert!(err.contains("nest deeper"), "unexpected error: {err}");
        let moderate = format!("{}x: 1{}", "view: v { ".repeat(100), " }".repeat(100));
        assert!(parse_file(&moderate).is_ok());
    }

    #[test]
    fn sql_chunks_end_at_the_double_semicolon_only() {
        // A single semicolon inside the chunk is content.
        // The chunk ends at the terminator, and parsing
        // continues after it.
        let items =
            parse_file("view: v { dimension: d { sql: SELECT 1; SELECT 2 ;; } }").expect("parses");
        let Item::Block(_, _, children) = &items[0] else {
            panic!("a view block");
        };
        let Item::Block(_, _, fields) = &children[0] else {
            panic!("a dimension block");
        };
        assert_eq!(
            prop(fields, "sql"),
            Some(&Value::Sql("SELECT 1; SELECT 2".to_string()))
        );
    }

    #[test]
    fn comments_inside_sql_chunks_survive_and_outside_do_not() {
        // Inside a SQL chunk the hash is SQL content. Outside,
        // it is a LookML comment and is skipped, so the file
        // below has exactly one property in the dimension.
        let text = "view: v {\n  # a comment\n  dimension: d {\n    sql: ${TABLE}.x -- keep # this\n    ;;\n  }\n}";
        let items = parse_file(text).expect("parses");
        let Item::Block(_, _, children) = &items[0] else {
            panic!("a view block");
        };
        let Item::Block(_, _, fields) = &children[0] else {
            panic!("a dimension block");
        };
        assert_eq!(fields.len(), 1);
        let Some(Value::Sql(sql)) = prop(fields, "sql") else {
            panic!("sql prop");
        };
        assert!(sql.contains("# this"), "got {sql}");
    }

    #[test]
    fn interpolation_is_captured_not_expanded() {
        assert_eq!(
            extract_refs("${amount} + ${customers.name} + ${TABLE}.id"),
            vec!["amount".to_string(), "customers.name".to_string()]
        );
    }

    #[test]
    fn include_globs_support_recursive_stars_and_windows_paths() {
        assert!(include_matches(
            "/views/**/*.view.lookml",
            "views/orders.view.lookml"
        ));
        assert!(include_matches(
            "/views/**/*.view.lookml",
            "./views\\core\\finance\\orders.view.lookml"
        ));
        assert!(!include_matches(
            "/views/*.view.lookml",
            "/views/core/orders.view.lookml"
        ));
        assert!(include_matches("*.view.lookml", "views/orders.view.lookml"));
    }
}
