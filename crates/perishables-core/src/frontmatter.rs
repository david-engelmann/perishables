//! A small reader for the YAML subset OKF frontmatter uses.
//!
//! The core crate is standard library only, so frontmatter is
//! parsed here rather than by an external YAML crate. The subset
//! covers what OKF bundles carry in practice, including plain and
//! quoted scalars, YAML `#` comments, flow maps such as
//! `generated: {by: x, at: y}`, flow lists, block maps, and block
//! lists of scalars or maps. Indentation is taken from the lines
//! themselves, so two-space and four-space styles both parse.
//! Anything outside the subset parses as a scalar string, which
//! keeps odd values visible to the checks instead of dropping them.

/// A parsed frontmatter value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    /// A scalar, quotes stripped.
    Str(String),
    /// A mapping, in document order.
    Map(Vec<(String, Value)>),
    /// A list.
    List(Vec<Value>),
}

impl Value {
    /// Look up a key in a mapping value.
    pub fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Map(entries) => entries.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    /// The scalar text of this value, when it is a scalar.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(text) => Some(text),
            _ => None,
        }
    }

    /// The items of this value as a list. A lone map or scalar
    /// counts as a one-item list, matching the way OKF allows a
    /// single `verified` or `sources` entry without list syntax.
    pub fn as_items(&self) -> Vec<&Value> {
        match self {
            Value::List(items) => items.iter().collect(),
            other => vec![other],
        }
    }
}

/// Strip an unquoted YAML `#` comment from a single line.
///
/// Per YAML 1.2, `#` starts a comment only outside single or double
/// quotes and only at the start of the line or after whitespace, so
/// URL fragments such as `https://example.com/doc#section` remain
/// intact.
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
                '#' if prev_ws => {
                    return line[..idx].trim_end();
                }
                c => {
                    prev_ws = c == ' ' || c == '\t';
                }
            },
        }
    }
    line
}

/// Extract and parse the frontmatter block of a Markdown document.
/// Returns `None` when the document has no frontmatter block.
pub fn parse_frontmatter(text: &str) -> Option<Value> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut lines = text.lines();
    if lines.next()?.trim() != "---" {
        return None;
    }
    let mut block: Vec<&str> = Vec::new();
    for line in lines {
        if line.trim() == "---" || line.trim() == "..." {
            let (value, _) = parse_block(&block, 0, 0);
            return Some(value);
        }
        block.push(strip_yaml_comment(line));
    }
    None
}

/// The body of a Markdown document, meaning everything after the
/// frontmatter block. Returns the whole text when there is no
/// frontmatter block.
pub fn body_of(text: &str) -> &str {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let Some(first_end) = text.find('\n') else {
        return text;
    };
    if text[..first_end].trim() != "---" {
        return text;
    }
    let mut rest = &text[first_end + 1..];
    loop {
        let Some(end) = rest.find('\n') else {
            let line = rest.trim();
            return if line == "---" || line == "..." {
                ""
            } else {
                text
            };
        };
        let line = rest[..end].trim();
        if line == "---" || line == "..." {
            return &rest[end + 1..];
        }
        rest = &rest[end + 1..];
    }
}

/// Detect a fenced code block opener (` ``` ` or `~~~`) and return
/// `(fence_char, fence_len, fence_indent, info_string)`.
fn fence_opener(line: &str) -> Option<(char, usize, usize, &str)> {
    let fence_indent = line.bytes().take_while(|&b| b == b' ').count();
    let trimmed = line[fence_indent..].trim_start();
    let first = trimmed.chars().next()?;
    if first != '`' && first != '~' {
        return None;
    }
    let count = trimmed.bytes().take_while(|b| *b == first as u8).count();
    if count < 3 {
        return None;
    }
    let info = &trimmed[count..];
    if first == '`' && info.contains('`') {
        return None;
    }
    Some((first, count, fence_indent, info.trim()))
}

/// Strip up to `max_spaces` leading `' '` bytes per CommonMark 4.5.
fn strip_up_to_spaces(line: &str, max_spaces: usize) -> &str {
    let n = line
        .bytes()
        .take(max_spaces)
        .take_while(|&b| b == b' ')
        .count();
    &line[n..]
}

/// Whether `line` closes an open fence of `(fence_char, min_len)`.
fn is_fence_closer(line: &str, fence_char: char, min_len: usize) -> bool {
    let trimmed = line.trim_start();
    let count = trimmed
        .bytes()
        .take_while(|b| *b == fence_char as u8)
        .count();
    count >= min_len && trimmed[count..].trim().is_empty()
}

/// Strip inline backtick code spans from a single prose line so code
/// spans such as `` `[^0-9]` `` are never mistaken for footnote
/// citations.
fn strip_inline_code(line: &str) -> String {
    let bytes = line.as_bytes();
    let mut out = String::with_capacity(line.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'`' {
            let mut ticks = 0;
            while i + ticks < bytes.len() && bytes[i + ticks] == b'`' {
                ticks += 1;
            }
            let mut scan = i + ticks;
            let mut closed = None;
            while scan < bytes.len() {
                if bytes[scan] == b'`' {
                    let mut run = 0;
                    while scan + run < bytes.len() && bytes[scan + run] == b'`' {
                        run += 1;
                    }
                    if run == ticks {
                        closed = Some(scan + run);
                        break;
                    }
                    scan += run;
                } else {
                    scan += 1;
                }
            }
            if let Some(after) = closed {
                out.push(' ');
                i = after;
                continue;
            }
            for _ in 0..ticks {
                out.push('`');
            }
            i += ticks;
        } else {
            let ch = line[i..].chars().next().unwrap_or('\0');
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

/// Whether a line is a Markdown footnote definition (`[^label]: ...`).
fn is_footnote_definition_line(line: &str) -> bool {
    let trimmed = line.trim_start();
    let Some(after) = trimmed.strip_prefix("[^") else {
        return false;
    };
    let Some(end) = after.find(']') else {
        return false;
    };
    let label = &after[..end];
    !label.is_empty()
        && !label.chars().any(char::is_whitespace)
        && after[end + 1..].starts_with(':')
}

/// The footnote labels a body cites, as in `[^audit-memo]`, in
/// first-appearance order without duplicates. Fenced code blocks,
/// inline code spans, and footnote definition lines (`[^label]:`)
/// are skipped so regex character classes like `[^0-9]` in code
/// never trigger false citation findings.
pub fn citation_labels(body: &str) -> Vec<String> {
    let mut labels: Vec<String> = Vec::new();
    let mut active_fence: Option<(char, usize)> = None;
    for line in body.lines() {
        if let Some((fc, flen)) = active_fence {
            if is_fence_closer(line, fc, flen) {
                active_fence = None;
            }
            continue;
        }
        if let Some((fc, flen, _, _)) = fence_opener(line) {
            active_fence = Some((fc, flen));
            continue;
        }
        if is_footnote_definition_line(line) {
            continue;
        }
        let cleaned = strip_inline_code(line);
        let mut rest = cleaned.as_str();
        while let Some(start) = rest.find("[^") {
            let after = &rest[start + 2..];
            let Some(end) = after.find(']') else {
                break;
            };
            let candidate = &after[..end];
            if !candidate.is_empty()
                && !candidate.chars().any(char::is_whitespace)
                && !candidate.contains('[')
                && !after[end + 1..].starts_with(':')
            {
                let owned = candidate.to_string();
                if !labels.contains(&owned) {
                    labels.push(owned);
                }
            }
            rest = &after[end + 1..];
        }
    }
    labels
}

/// The fenced code blocks of a body, as `(language, code)` pairs.
/// Info-string attributes after the language token (for example
/// ```` ```python title="x" ````) are stripped from the language id.
pub fn code_blocks(body: &str) -> Vec<(String, String)> {
    let mut blocks = Vec::new();
    let mut current: Option<(char, usize, usize, String, String)> = None;
    for line in body.lines() {
        match &mut current {
            None => {
                if let Some((fc, flen, findent, info)) = fence_opener(line) {
                    let lang = info
                        .split_whitespace()
                        .next()
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    current = Some((fc, flen, findent, lang, String::new()));
                }
            }
            Some((fc, flen, findent, _, code)) => {
                if is_fence_closer(line, *fc, *flen) {
                    if let Some((_, _, _, lang, code)) = current.take() {
                        blocks.push((lang, code));
                    }
                } else {
                    code.push_str(strip_up_to_spaces(line, *findent));
                    code.push('\n');
                }
            }
        }
    }
    blocks
}

/// UTF-8-safe ASCII case-insensitive substring search.
///
/// Callers pass pure-ASCII needles, so any byte-window match lies on
/// single-byte ASCII code points and is guaranteed to be a valid
/// UTF-8 character boundary in `haystack`.
fn find_ascii_ci(haystack: &str, needle: &str) -> Option<usize> {
    debug_assert!(needle.is_ascii());
    if needle.is_empty() {
        return Some(0);
    }
    haystack
        .as_bytes()
        .windows(needle.len())
        .position(|window| window.eq_ignore_ascii_case(needle.as_bytes()))
}

/// The attested result a concept body claims, under the v1 corpus
/// profile convention. The claim lives in a `Claimed result` section
/// and is the first value stated after `claimed ... is `, as in
/// `"The attested result claimed for this computation is 42."` A
/// body without such a statement claims nothing.
pub fn claimed_result(body: &str) -> Option<String> {
    let section = find_ascii_ci(body, "claimed result")?;
    let after = &body[section..];
    let claimed = find_ascii_ci(after, "claimed")?;
    let rest = &after[claimed + "claimed".len()..];
    let is = find_ascii_ci(rest, " is ")?;
    let mut chars = rest[is + 4..]
        .chars()
        .skip_while(|c| c.is_whitespace() || *c == '"' || *c == '`')
        .peekable();
    let mut token = String::new();
    while let Some(c) = chars.next() {
        if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
            token.push(c);
        } else if c == '.' && chars.peek().is_some_and(|next| next.is_ascii_digit()) {
            // A dot belongs to the value only as a decimal point,
            // never as the full stop that ends the sentence.
            token.push(c);
        } else {
            break;
        }
    }
    let token = token.trim_end_matches('.').to_string();
    if token.is_empty() { None } else { Some(token) }
}

fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

fn unquote(text: &str) -> String {
    let text = text.trim();
    if text.len() >= 2 {
        let bytes = text.as_bytes();
        if bytes[0] == b'"' && bytes[text.len() - 1] == b'"' {
            let inner = &text[1..text.len() - 1];
            let mut out = String::with_capacity(inner.len());
            let mut chars = inner.chars();
            while let Some(c) = chars.next() {
                if c == '\\' {
                    match chars.next() {
                        Some('n') => out.push('\n'),
                        Some('r') => out.push('\r'),
                        Some('t') => out.push('\t'),
                        Some('"') => out.push('"'),
                        Some('\\') => out.push('\\'),
                        Some(other) => {
                            out.push('\\');
                            out.push(other);
                        }
                        None => out.push('\\'),
                    }
                } else {
                    out.push(c);
                }
            }
            return out;
        }
        if bytes[0] == b'\'' && bytes[text.len() - 1] == b'\'' {
            return text[1..text.len() - 1].replace("''", "'");
        }
    }
    text.to_string()
}

/// Whether a list item body reads as a mapping entry. A mapping
/// entry is a simple key, then a colon, then a space or the end of
/// the line. A bare URL fails the test because its colon is
/// followed by slashes, not a space, so URLs stay scalars.
fn looks_like_mapping_entry(text: &str) -> bool {
    match text.split_once(':') {
        Some((key, rest)) => {
            !key.is_empty()
                && !key.contains(char::is_whitespace)
                && !key.contains('/')
                && (rest.is_empty() || rest.starts_with(' '))
        }
        None => false,
    }
}

/// Whether a quote character at this position opens a quoted
/// scalar. A quote opens only where a scalar can start: at the
/// start of the text or after a space, an opening bracket, a
/// comma, or a colon. An apostrophe inside a plain scalar, as in
/// the name o'brien, is literal text and opens nothing. Both flow
/// scanners share this rule so depth counting and comma splitting
/// always agree about what is quoted.
fn quote_can_open(prev: Option<char>) -> bool {
    matches!(prev, None | Some(' ' | '\t' | '{' | '[' | ',' | ':'))
}

/// Split a flow collection body on top-level commas, respecting
/// quotes, backslash escapes, and nested brackets.
fn split_flow(body: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    let mut escaped = false;
    let mut prev: Option<char> = None;
    let mut current = String::new();
    for ch in body.chars() {
        match quote {
            Some(q) => {
                current.push(ch);
                if q == '"' && escaped {
                    escaped = false;
                } else if q == '"' && ch == '\\' {
                    escaped = true;
                } else if ch == q {
                    quote = None;
                }
            }
            None => match ch {
                '"' | '\'' if quote_can_open(prev) => {
                    quote = Some(ch);
                    current.push(ch);
                }
                '{' | '[' => {
                    depth += 1;
                    current.push(ch);
                }
                '}' | ']' => {
                    depth -= 1;
                    current.push(ch);
                }
                ',' if depth == 0 => {
                    parts.push(current.trim().to_string());
                    current = String::new();
                }
                _ => current.push(ch),
            },
        }
        prev = Some(ch);
    }
    if !current.trim().is_empty() {
        parts.push(current.trim().to_string());
    }
    parts
}

/// An incremental bracket-depth scan over flow text, counting
/// brackets outside quoted strings. The state carries across
/// feeds, so a collection spanning many lines costs one pass over
/// each line rather than a rescan of everything joined so far.
/// An unterminated quote reports a positive depth, so a malformed
/// fragment keeps consuming lines until the input ends and the
/// caller falls back to the opaque-string reading.
struct FlowScan {
    depth: i32,
    quote: Option<char>,
    escaped: bool,
    prev: Option<char>,
}

impl FlowScan {
    fn new() -> Self {
        FlowScan {
            depth: 0,
            quote: None,
            escaped: false,
            prev: None,
        }
    }

    fn feed(&mut self, text: &str) {
        for ch in text.chars() {
            match self.quote {
                Some(q) => {
                    if q == '"' && self.escaped {
                        self.escaped = false;
                    } else if q == '"' && ch == '\\' {
                        self.escaped = true;
                    } else if ch == q {
                        self.quote = None;
                    }
                }
                None => match ch {
                    '"' | '\'' if quote_can_open(self.prev) => self.quote = Some(ch),
                    '{' | '[' => self.depth += 1,
                    '}' | ']' => self.depth -= 1,
                    _ => {}
                },
            }
            self.prev = Some(ch);
        }
    }

    fn depth(&self) -> i32 {
        if self.quote.is_some() {
            self.depth.max(1)
        } else {
            self.depth
        }
    }
}

/// Join a flow collection that opens in `first` with following
/// lines until its brackets balance, returning the joined text and
/// how many of the `rest` lines were consumed. Lines join with one
/// space, the fold YAML applies inside flow collections. The
/// consumption commits only when the joined text ends at the
/// closing bracket that balanced it, so a fragment whose balance
/// arrives with trailing junk after the closer, or one that never
/// balances, returns the first line alone with zero consumed, and
/// the caller keeps the historical opaque-string reading of it.
fn collect_flow(first: &str, rest: &[&str]) -> (String, usize) {
    let mut joined = first.trim().to_string();
    let mut scan = FlowScan::new();
    scan.feed(&joined);
    let mut consumed = 0;
    while scan.depth() > 0 && consumed < rest.len() {
        scan.feed(" ");
        scan.feed(rest[consumed].trim());
        joined.push(' ');
        joined.push_str(rest[consumed].trim());
        consumed += 1;
    }
    if scan.depth() > 0 || !joined.trim_end().ends_with(['}', ']']) {
        return (first.trim().to_string(), 0);
    }
    (joined, consumed)
}

/// The deepest flow nesting the inline parser will descend.
/// Past the bound the remaining text degrades to an opaque
/// string, the same reading an unbalanced flow fragment gets,
/// so a crafted bundle cannot overflow the stack through a
/// nested flow value. The bound matches the semantic crate's
/// parser bounds.
const MAX_FLOW_DEPTH: usize = 256;

fn parse_inline(text: &str) -> Value {
    parse_inline_at(text, 0)
}

fn parse_inline_at(text: &str, depth: usize) -> Value {
    let text = text.trim();
    if depth >= MAX_FLOW_DEPTH {
        return Value::Str(unquote(text));
    }
    if let Some(body) = text.strip_prefix('{').and_then(|t| t.strip_suffix('}')) {
        let mut entries = Vec::new();
        for part in split_flow(body) {
            if let Some((key, value)) = part.split_once(':') {
                entries.push((unquote(key), parse_inline_at(value, depth + 1)));
            }
        }
        return Value::Map(entries);
    }
    if let Some(body) = text.strip_prefix('[').and_then(|t| t.strip_suffix(']')) {
        return Value::List(
            split_flow(body)
                .iter()
                .map(|p| parse_inline_at(p, depth + 1))
                .collect(),
        );
    }
    Value::Str(unquote(text))
}

/// The deepest block nesting the block parser will descend.
/// Past the bound the block's subtree is skipped and reads as
/// an empty map, so a crafted bundle cannot overflow the
/// stack. The bound matches the workspace's other parser
/// bounds.
const MAX_BLOCK_DEPTH: usize = 256;

/// Parse a block starting at or after `start`, whose entries sit
/// deeper than `min_indent`. The block indent is adopted from its
/// first content line, so any consistent indent style parses.
/// Returns the value and the index of the first line not consumed.
fn parse_block(lines: &[&str], start: usize, min_indent: usize) -> (Value, usize) {
    parse_block_at(lines, start, min_indent, 0)
}

fn parse_block_at(lines: &[&str], start: usize, min_indent: usize, depth: usize) -> (Value, usize) {
    if depth > MAX_BLOCK_DEPTH {
        // Too deep to descend. Skip the subtree, consuming the
        // lines the block itself would have claimed, and read
        // the block as an empty map. Lines after the subtree
        // still parse.
        let mut first = start;
        while first < lines.len() && lines[first].trim().is_empty() {
            first += 1;
        }
        if first >= lines.len() || indent_of(lines[first]) < min_indent {
            return (Value::Map(Vec::new()), start);
        }
        let adopted = indent_of(lines[first]);
        let dash_led =
            lines[first].trim_start() == "-" || lines[first].trim_start().starts_with("- ");
        let mut j = start;
        while j < lines.len() {
            let line = lines[j];
            if line.trim().is_empty() {
                j += 1;
                continue;
            }
            if indent_of(line) < adopted {
                break;
            }
            if dash_led
                && indent_of(line) == adopted
                && !(line.trim_start() == "-" || line.trim_start().starts_with("- "))
            {
                break;
            }
            j += 1;
        }
        return (Value::Map(Vec::new()), j);
    }
    let mut i = start;
    while i < lines.len() && lines[i].trim().is_empty() {
        i += 1;
    }
    if i >= lines.len() || indent_of(lines[i]) < min_indent {
        return (Value::Map(Vec::new()), start);
    }
    let indent = indent_of(lines[i]);
    let first = lines[i].trim_start();
    if first == "-" || first.starts_with("- ") {
        let mut items = Vec::new();
        while i < lines.len() {
            let line = lines[i];
            if line.trim().is_empty() {
                i += 1;
                continue;
            }
            let trimmed = line.trim_start();
            if indent_of(line) != indent || !(trimmed == "-" || trimmed.starts_with("- ")) {
                break;
            }
            let after = trimmed.strip_prefix('-').unwrap_or("").trim_start();
            let content_col = indent + 2;
            let mut synthetic: Vec<String> = Vec::new();
            if !after.is_empty() {
                synthetic.push(format!("{}{}", " ".repeat(content_col), after));
            }
            let mut j = i + 1;
            while j < lines.len() {
                let next = lines[j];
                if next.trim().is_empty() {
                    j += 1;
                    continue;
                }
                if indent_of(next) > indent {
                    synthetic.push(next.to_string());
                    j += 1;
                } else {
                    break;
                }
            }
            let mut advance = j;
            if after.starts_with('{') || after.starts_with('[') {
                // The item's gathered lines are the first supply. A
                // flow continuation may also sit at or below the
                // dash indent, where the gatherer stopped, so the
                // remaining input is the rest of the supply: nothing
                // else can intervene inside an unclosed collection.
                let gathered = synthetic.len() - 1;
                let mut supply: Vec<&str> = synthetic[1..].iter().map(String::as_str).collect();
                supply.extend_from_slice(&lines[j..]);
                let (joined, consumed) = collect_flow(after, &supply);
                items.push(parse_inline(&joined));
                advance = j + consumed.saturating_sub(gathered);
            } else if after.is_empty() || looks_like_mapping_entry(after) {
                let refs: Vec<&str> = synthetic.iter().map(String::as_str).collect();
                let (value, _) = parse_block_at(&refs, 0, content_col, depth + 1);
                items.push(value);
            } else {
                items.push(Value::Str(unquote(after)));
            }
            i = advance;
        }
        return (Value::List(items), i);
    }
    let mut entries: Vec<(String, Value)> = Vec::new();
    while i < lines.len() {
        let line = lines[i];
        if line.trim().is_empty() {
            i += 1;
            continue;
        }
        if indent_of(line) != indent {
            break;
        }
        let Some((key, rest)) = line.trim().split_once(':') else {
            break;
        };
        let key = unquote(key);
        let rest = rest.trim();
        if rest.is_empty() {
            let mut peek = i + 1;
            while peek < lines.len() && lines[peek].trim().is_empty() {
                peek += 1;
            }
            let floor = if peek < lines.len()
                && (lines[peek].trim_start() == "-" || lines[peek].trim_start().starts_with("- "))
                && indent_of(lines[peek]) >= indent
            {
                indent_of(lines[peek])
            } else {
                indent + 1
            };
            let (value, next) = parse_block_at(lines, i + 1, floor, depth + 1);
            entries.push((key, value));
            i = next;
        } else if rest.starts_with('{') || rest.starts_with('[') {
            // A flow collection may span lines. Accumulate until it
            // balances, whatever the continuation indents are,
            // because nothing else can intervene inside an unclosed
            // collection. An unbalanced fragment keeps the old
            // opaque-string reading and consumes nothing extra.
            let (joined, consumed) = collect_flow(rest, &lines[i + 1..]);
            entries.push((key, parse_inline(&joined)));
            i += 1 + consumed;
        } else if rest.starts_with('"') || rest.starts_with('\'') {
            entries.push((key, parse_inline(rest)));
            i += 1;
        } else {
            // A plain scalar folds: following lines that sit deeper
            // than the key are continuations of the scalar, joined
            // with one space, or with a line feed where blank lines
            // separate the parts. Producer tools wrap long
            // descriptions this way, and ending the map at the first
            // continuation line would silently drop every key the
            // scalar precedes.
            let mut scalar = rest.to_string();
            let mut next = i + 1;
            let mut pending_blank = false;
            while next < lines.len() {
                let cont = lines[next];
                if cont.trim().is_empty() {
                    pending_blank = true;
                    next += 1;
                    continue;
                }
                if cont.trim_start().starts_with('#') || indent_of(cont) <= indent {
                    break;
                }
                scalar.push(if pending_blank { '\n' } else { ' ' });
                scalar.push_str(cont.trim());
                pending_blank = false;
                next += 1;
            }
            entries.push((key, Value::Str(unquote(&scalar))));
            i = next;
        }
    }
    (Value::Map(entries), i)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multi_line_flow_map_parses_whole() {
        let text = "---\ntype: metric\ngenerated: { by: \"process:etl\",\n  at: \"2026-10-01T09:00:00Z\" }\nverified:\n  - by: \"human:a\"\n    at: \"2026-06-25T09:00:00Z\"\n---\n";
        let fm = parse_frontmatter(text).expect("frontmatter");
        let generated = fm.get("generated").expect("generated");
        assert_eq!(
            generated.get("by").and_then(Value::as_str),
            Some("process:etl")
        );
        assert_eq!(
            generated.get("at").and_then(Value::as_str),
            Some("2026-10-01T09:00:00Z")
        );
        let items = fm.get("verified").expect("verified").as_items();
        assert_eq!(items.len(), 1);
    }

    #[test]
    fn multi_line_flow_list_parses_whole() {
        let text = "---\ntype: metric\nverified: [\n  {by: \"human:a\", at: \"2026-07-01\"},\n  {by: \"team:b\", at: \"2026-07-02\"},\n]\nstatus: stable\n---\n";
        let fm = parse_frontmatter(text).expect("frontmatter");
        let items = fm.get("verified").expect("verified").as_items();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].get("by").and_then(Value::as_str), Some("human:a"));
        assert_eq!(items[1].get("by").and_then(Value::as_str), Some("team:b"));
        assert_eq!(fm.get("status").and_then(Value::as_str), Some("stable"));
    }

    #[test]
    fn multi_line_flow_map_inside_a_list_item_parses_whole() {
        let text = "---\ntype: metric\nsources:\n  - {id: etl,\n    resource: https://example.com/etl}\n---\n";
        let fm = parse_frontmatter(text).expect("frontmatter");
        let items = fm.get("sources").expect("sources").as_items();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].get("id").and_then(Value::as_str), Some("etl"));
        assert_eq!(
            items[0].get("resource").and_then(Value::as_str),
            Some("https://example.com/etl")
        );
    }

    #[test]
    fn flow_map_with_an_apostrophe_in_a_plain_scalar_parses_whole() {
        let text = "---\ntype: metric\ngenerated: { by: o'brien, at: \"2026-10-01\",\n  note: x }\nstatus: stable\n---\n";
        let fm = parse_frontmatter(text).expect("frontmatter");
        let generated = fm.get("generated").expect("generated");
        assert_eq!(generated.get("by").and_then(Value::as_str), Some("o'brien"));
        assert_eq!(
            generated.get("at").and_then(Value::as_str),
            Some("2026-10-01")
        );
        assert_eq!(fm.get("status").and_then(Value::as_str), Some("stable"));
    }

    #[test]
    fn flow_item_continuation_at_the_dash_indent_parses_whole() {
        let text = "---\ntype: metric\nsources:\n- {id: etl,\nresource: https://example.com/etl}\nstatus: stable\n---\n";
        let fm = parse_frontmatter(text).expect("frontmatter");
        let items = fm.get("sources").expect("sources").as_items();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].get("id").and_then(Value::as_str), Some("etl"));
        assert_eq!(
            items[0].get("resource").and_then(Value::as_str),
            Some("https://example.com/etl")
        );
        assert_eq!(fm.get("status").and_then(Value::as_str), Some("stable"));
    }

    #[test]
    fn spurious_balance_with_trailing_junk_keeps_the_following_keys() {
        let text = "---\ntype: metric\ngenerated: { by: \"process:etl\",\nstatus: stable\nnote: closing } here\n---\n";
        let fm = parse_frontmatter(text).expect("frontmatter");
        assert!(fm.get("generated").and_then(Value::as_str).is_some());
        assert_eq!(fm.get("status").and_then(Value::as_str), Some("stable"));
        assert_eq!(
            fm.get("note").and_then(Value::as_str),
            Some("closing } here")
        );
    }

    #[test]
    fn unbalanced_flow_fragment_stays_an_opaque_string() {
        let text = "---\ntype: metric\ngenerated: { by: \"process:etl\",\n---\n";
        let fm = parse_frontmatter(text).expect("frontmatter");
        assert!(fm.get("generated").and_then(Value::as_str).is_some());
    }

    #[test]
    fn wrapped_plain_scalar_folds_and_later_keys_survive() {
        let text = "---\ntype: metric\ndescription: All blocks from the Bitcoin blockchain, including block headers,\n  transaction counts, sizes, and timestamps.\nsources:\n- resource: https://example.com/etl\n  id: etl\n- id: bip-141\n  resource: https://example.com/bip\n---\n";
        let fm = parse_frontmatter(text).expect("frontmatter");
        assert_eq!(
            fm.get("description").and_then(Value::as_str),
            Some(
                "All blocks from the Bitcoin blockchain, including block headers, transaction counts, sizes, and timestamps."
            )
        );
        let items = fm.get("sources").expect("sources").as_items();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].get("id").and_then(Value::as_str), Some("etl"));
        assert_eq!(items[1].get("id").and_then(Value::as_str), Some("bip-141"));
    }

    #[test]
    fn deeply_nested_flow_values_degrade_to_opaque_strings() {
        let deep = format!("{}{}", "[".repeat(300), "]".repeat(300));
        let text = format!("---\ntype: metric\ndescription: {deep}\nstatus: stable\n---\n");
        let fm = parse_frontmatter(&text).expect("frontmatter");
        // The value parses without overflowing the stack, its
        // innermost levels degrading to an opaque string, and
        // the keys after it survive. The walk pins the
        // degradation itself: past the bound the nested lists
        // end in a string, where an unbounded parser ends in
        // an empty list 300 levels down.
        let mut value = fm.get("description").expect("description");
        let mut levels = 0;
        while let Value::List(items) = value {
            assert_eq!(items.len(), 1);
            value = &items[0];
            levels += 1;
            assert!(levels <= 300, "the walk must terminate");
        }
        assert!(matches!(value, Value::Str(_)), "bottom is {value:?}");
        assert!(levels <= MAX_FLOW_DEPTH, "walked {levels} list levels");
        assert_eq!(fm.get("status").and_then(Value::as_str), Some("stable"));
        // Moderate nesting still parses structurally.
        let text = "---\ntype: metric\ngenerated: { by: process:etl, at: \"2026-01-01\" }\n---\n";
        let fm = parse_frontmatter(text).expect("frontmatter");
        assert_eq!(
            fm.get("generated")
                .and_then(|g| g.get("by"))
                .and_then(Value::as_str),
            Some("process:etl")
        );
    }

    #[test]
    fn deeply_nested_block_maps_degrade_to_an_empty_map() {
        fn structural_depth(value: &Value) -> usize {
            match value {
                Value::Map(entries) => entries
                    .iter()
                    .map(|(_, v)| 1 + structural_depth(v))
                    .max()
                    .unwrap_or(0),
                Value::List(items) => items
                    .iter()
                    .map(|v| 1 + structural_depth(v))
                    .max()
                    .unwrap_or(0),
                Value::Str(_) => 0,
            }
        }
        let mut text = String::from("---\ntype: metric\n");
        for level in 0..300 {
            text.push_str(&format!("{}k{level}:\n", "  ".repeat(level)));
        }
        text.push_str(&format!("{}leaf: 1\n", "  ".repeat(300)));
        text.push_str("status: stable\n---\n");
        let fm = parse_frontmatter(&text).expect("frontmatter");
        // The parse completes, the top key exists, its subtree
        // is cut at the bound rather than descending all 300
        // levels, and the key after the subtree survives.
        let top = fm.get("k0").expect("k0");
        assert!(
            structural_depth(top) <= MAX_BLOCK_DEPTH + 2,
            "structural depth {} exceeds the bound",
            structural_depth(top)
        );
        assert_eq!(fm.get("status").and_then(Value::as_str), Some("stable"));
        // Moderate nesting still parses to its full depth.
        let mut text = String::from("---\ntype: metric\n");
        for level in 0..50 {
            text.push_str(&format!("{}k{level}:\n", "  ".repeat(level)));
        }
        text.push_str(&format!("{}leaf: 1\n", "  ".repeat(50)));
        text.push_str("---\n");
        let fm = parse_frontmatter(&text).expect("frontmatter");
        assert_eq!(structural_depth(fm.get("k0").expect("k0")), 50);
    }

    #[test]
    fn wrapped_plain_scalar_across_a_blank_line_keeps_later_keys() {
        let text = "---\ntype: metric\ndescription: First part of a long description\n\n  second part after a blank line\nstatus: stable\nsources:\n  - id: d-source\n    resource: https://example.com/d\n---\n";
        let fm = parse_frontmatter(text).expect("frontmatter");
        assert_eq!(
            fm.get("description").and_then(Value::as_str),
            Some("First part of a long description\nsecond part after a blank line")
        );
        assert_eq!(fm.get("status").and_then(Value::as_str), Some("stable"));
        let items = fm.get("sources").expect("sources").as_items();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].get("id").and_then(Value::as_str), Some("d-source"));
    }

    #[test]
    fn wrapped_plain_scalar_before_verified_keeps_the_events() {
        let text = "---\ntype: metric\ndescription: A long description that the producer wrapped across\n  two lines for readability.\nverified:\n  - by: \"human:a\"\n    at: \"2026-07-01\"\n---\n";
        let fm = parse_frontmatter(text).expect("frontmatter");
        let items = fm.get("verified").expect("verified").as_items();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].get("by").and_then(Value::as_str), Some("human:a"));
    }

    #[test]
    fn flow_and_block_forms() {
        let text = "---\ntype: metric\nverified:\n  - {by: \"human:a\", at: \"2026-07-01\"}\ngenerated:\n  by: reference_agent/test\n  at: \"2026-06-30T15:30:49Z\"\n---\nbody\n";
        let fm = parse_frontmatter(text).expect("frontmatter");
        assert_eq!(fm.get("type").and_then(Value::as_str), Some("metric"));
        let verified = fm.get("verified").expect("verified");
        let items = verified.as_items();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].get("by").and_then(Value::as_str), Some("human:a"));
        let generated = fm.get("generated").expect("generated");
        assert_eq!(
            generated.get("by").and_then(Value::as_str),
            Some("reference_agent/test")
        );
    }

    #[test]
    fn yaml_comments_are_stripped_without_harming_urls_or_quotes() {
        let text = "---\n# leading comment\ntype: Metric # inline comment\nstatus: stable # another\nsources:\n  # indented comment\n  - id: \"hash#1\" # comment\n    resource: https://example.com/doc#section\n---\n";
        let fm = parse_frontmatter(text).expect("frontmatter");
        assert_eq!(fm.get("type").and_then(Value::as_str), Some("Metric"));
        assert_eq!(fm.get("status").and_then(Value::as_str), Some("stable"));
        let items = fm.get("sources").expect("sources").as_items();
        assert_eq!(items[0].get("id").and_then(Value::as_str), Some("hash#1"));
        assert_eq!(
            items[0].get("resource").and_then(Value::as_str),
            Some("https://example.com/doc#section")
        );
    }

    #[test]
    fn citations_skip_fenced_and_inline_code_and_definitions() {
        let body = "Prose cites [^real-ref] and inline `[^0-9]`.\n\n```python title=\"demo\"\nx = re.sub(r\"[^a-z]\", \"\", s)\n```\n\n~~~\n[^tilde-code]\n~~~\n\n[^real-ref]: https://example.com\n[^only-def]: Footnote text\n";
        assert_eq!(citation_labels(body), vec!["real-ref".to_string()]);
        let blocks = code_blocks(body);
        assert_eq!(blocks.len(), 2);
        assert_eq!(blocks[0].0, "python");
    }

    #[test]
    fn indented_fenced_code_blocks_strip_fence_indent() {
        let body = "- Step 1\n  ```python\n  x = 6\n  if x > 0:\n      result = x * 7\n  ```\n";
        let blocks = code_blocks(body);
        assert_eq!(blocks.len(), 1);
        assert_eq!(blocks[0].0, "python");
        assert_eq!(blocks[0].1, "x = 6\nif x > 0:\n    result = x * 7\n");
    }

    #[test]
    fn claimed_result_handles_multibyte_unicode_without_panic() {
        let body = "# İstanbul Report 🦀\n\n## Claimed result\n\nThe attested result claimed for this computation is 17.5.\n";
        assert_eq!(claimed_result(body), Some("17.5".to_string()));
    }

    #[test]
    fn block_list_of_maps() {
        let text = "---\ntype: metric\nsources:\n  - id: memos/launch\n    resource: \"/sources/memo.md\"\n  - id: other\n    resource: \"https://example.com/x\"\n---\n";
        let fm = parse_frontmatter(text).expect("frontmatter");
        let items = fm.get("sources").expect("sources").as_items();
        assert_eq!(items.len(), 2);
        assert_eq!(
            items[0].get("resource").and_then(Value::as_str),
            Some("/sources/memo.md")
        );
        assert_eq!(items[1].get("id").and_then(Value::as_str), Some("other"));
    }

    #[test]
    fn block_list_of_urls_stays_scalar() {
        let text = "---\ntype: metric\nsee_also:\n  - https://example.com/a\n  - https://example.com/b\n---\n";
        let fm = parse_frontmatter(text).expect("frontmatter");
        let items = fm.get("see_also").expect("see_also").as_items();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].as_str(), Some("https://example.com/a"));
    }

    #[test]
    fn four_space_indent_parses() {
        let text = "---\ntype: metric\ngenerated:\n    by: agent/x\n    at: \"2026-06-30\"\n---\n";
        let fm = parse_frontmatter(text).expect("frontmatter");
        let generated = fm.get("generated").expect("generated");
        assert_eq!(generated.get("by").and_then(Value::as_str), Some("agent/x"));
    }

    #[test]
    fn no_frontmatter() {
        assert!(parse_frontmatter("# Title\nbody\n").is_none());
    }
}
