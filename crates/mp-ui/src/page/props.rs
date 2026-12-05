//! The page's details, Obsidian's Properties (M&P Notes plan, step 1 piece C): the
//! frontmatter read by our own small reader (the YAML pages hold: `key: value`, quoted
//! values, `[a, b]`, `- item` lists, `|` / `>` text; a value with keys under it is kept
//! whole and shown as Obsidian shows what it can't draw), each value's kind guessed as
//! Obsidian 1.15.1 guesses it (`cE` in its `app.js`, read 2026-11-24).

/// A value as the reader took it.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    /// As written (`42`, `3.5`).
    Number(String),
    Text(String),
    List(Vec<Value>),
    Map(Vec<(String, Value)>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Prop {
    pub key: String,
    pub value: Value,
}

/// How Obsidian draws a value (its property types).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Text,
    List,
    Tags,
    Aliases,
    Number,
    Checkbox,
    Date,
    DateTime,
    /// Keys under keys, a list of lists: shown as written, Obsidian's warning colour.
    Unknown,
}

/// Its kind: three keys have their own (Obsidian's `Dc`), the rest by the value's look.
/// shortcut: a vault's `.obsidian/types.json` (a kind picked by hand) is not read; none
/// of his vaults has one (2026-11-24).
pub fn kind(key: &str, value: &Value) -> Kind {
    match key.to_lowercase().as_str() {
        "tags" => return Kind::Tags,
        "aliases" => return Kind::Aliases,
        "cssclasses" => return Kind::List,
        _ => {}
    }
    match value {
        Value::Null => Kind::Text,
        Value::Text(t) if date_time(t).is_some() => Kind::DateTime,
        Value::Text(t) if date(t).is_some() => Kind::Date,
        Value::Text(_) => Kind::Text,
        Value::Number(_) => Kind::Number,
        Value::Bool(_) => Kind::Checkbox,
        Value::List(items) if items.iter().all(|i| matches!(i, Value::Text(_) | Value::Number(_) | Value::Null)) => Kind::List,
        _ => Kind::Unknown,
    }
}

/// The frontmatter's keys in order.
pub fn read(yaml: &str) -> Vec<Prop> {
    let lines: Vec<(usize, &str)> = yaml.lines().filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#')).map(|l| (l.len() - l.trim_start().len(), l.trim_end())).collect();
    let mut at = 0;
    match node(&lines, &mut at) {
        Value::Map(m) => m.into_iter().map(|(key, value)| Prop { key, value }).collect(),
        _ => Vec::new(),
    }
}

fn item(l: &str) -> bool {
    let t = l.trim_start();
    t == "-" || t.starts_with("- ")
}

/// The block starting at `at`: a list (`- `) or keys, all at its first line's step in.
fn node(lines: &[(usize, &str)], at: &mut usize) -> Value {
    let Some(&(indent, first)) = lines.get(*at) else { return Value::Null };
    if item(first) {
        let mut items = Vec::new();
        while let Some(&(i, l)) = lines.get(*at) {
            if i != indent || !item(l) {
                break;
            }
            *at += 1;
            let rest = l.trim_start()[1..].trim_start();
            items.push(if rest.is_empty() { under(lines, at, indent, false) } else { inline(rest) });
        }
        return Value::List(items);
    }
    let mut keys = Vec::new();
    while let Some(&(i, l)) = lines.get(*at) {
        if i < indent {
            break;
        }
        *at += 1;
        // A line deeper than its keys with no key over it: left out.
        let Some((key, rest)) = pair(l.trim_start()).filter(|_| i == indent) else { continue };
        let value = match rest.chars().next() {
            None => under(lines, at, indent, true),
            Some('|' | '>') => {
                let mut words = Vec::new();
                while let Some(&(j, w)) = lines.get(*at).filter(|(j, _)| *j > indent) {
                    words.push(&w[j.min(w.len())..]);
                    *at += 1;
                }
                Value::Text(words.join(if rest.starts_with('|') { "\n" } else { " " }))
            }
            Some(_) => inline(rest),
        };
        keys.push((key, value));
    }
    Value::Map(keys)
}

/// What sits under a key or a bare `-`: the lines stepped further in (or a list at the
/// key's own step, which YAML allows), else nothing.
fn under(lines: &[(usize, &str)], at: &mut usize, indent: usize, key: bool) -> Value {
    match lines.get(*at) {
        Some(&(i, l)) if i > indent || (key && i == indent && item(l)) => node(lines, at),
        _ => Value::Null,
    }
}

/// `key: rest` (the key may be quoted), the colon followed by a space or the line's end.
fn pair(line: &str) -> Option<(String, &str)> {
    let (key, rest) = if let Some(q) = line.chars().next().filter(|c| *c == '"' || *c == '\'') {
        let end = line[1..].find(q)? + 1;
        (line[1..end].to_string(), line[end + 1..].trim_start().strip_prefix(':')?)
    } else {
        let at = line.match_indices(':').map(|(i, _)| i).find(|&i| line[i + 1..].is_empty() || line[i + 1..].starts_with([' ', '\t']))?;
        (line[..at].trim().to_string(), &line[at + 1..])
    };
    (!key.is_empty()).then(|| (key, rest.trim()))
}

/// A value on one line: `[a, b]`, `{a: 1}`, or one plain or quoted value.
fn inline(s: &str) -> Value {
    let s = s.trim();
    if let Some(inside) = s.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
        return Value::List(split(inside).into_iter().map(scalar).collect());
    }
    if let Some(inside) = s.strip_prefix('{').and_then(|r| r.strip_suffix('}')) {
        return Value::Map(split(inside).into_iter().filter_map(|p| pair(p).map(|(k, v)| (k, scalar(v)))).collect());
    }
    scalar(s)
}

/// `a, "b, c", d` cut at the commas outside quotes.
fn split(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut from, mut quote) = (0, None);
    for (i, c) in s.char_indices() {
        match (c, quote) {
            ('"' | '\'', None) => quote = Some(c),
            (q, Some(open)) if q == open => quote = None,
            (',', None) => {
                out.push(s[from..i].trim());
                from = i + 1;
            }
            _ => {}
        }
    }
    out.push(s[from..].trim());
    out.retain(|p| !p.is_empty());
    out
}

/// One value: quoted words as written, `true` / `false`, a number, nothing, or words
/// (less a ` # comment`), as YAML's core schema reads them.
fn scalar(s: &str) -> Value {
    let s = s.trim();
    if let Some(inside) = s.strip_prefix('"').and_then(|r| r.strip_suffix('"')) {
        return Value::Text(inside.replace("\\\"", "\"").replace("\\\\", "\\"));
    }
    if let Some(inside) = s.strip_prefix('\'').and_then(|r| r.strip_suffix('\'')) {
        return Value::Text(inside.replace("''", "'"));
    }
    let s = s.find(" #").map_or(s, |i| s[..i].trim_end());
    match s {
        "" | "~" | "null" | "Null" | "NULL" => Value::Null,
        "true" | "True" | "TRUE" => Value::Bool(true),
        "false" | "False" | "FALSE" => Value::Bool(false),
        _ if number(s) => Value::Number(s.to_string()),
        _ => Value::Text(s.to_string()),
    }
}

/// YAML's decimal numbers: `42`, `-3.5`, `.5`, `1e3`.
fn number(s: &str) -> bool {
    let s = s.strip_prefix(['-', '+']).unwrap_or(s);
    let (digits, exp) = match s.split_once(['e', 'E']) {
        Some((d, e)) => (d, Some(e.strip_prefix(['-', '+']).unwrap_or(e))),
        None => (s, None),
    };
    let (whole, part) = digits.split_once('.').unwrap_or((digits, ""));
    let all = |p: &str| p.bytes().all(|b| b.is_ascii_digit());
    !(whole.is_empty() && part.is_empty()) && all(whole) && all(part) && exp.is_none_or(|e| !e.is_empty() && all(e))
}

/// `YYYY-MM-DD` (Obsidian's `Mbe`): its year, month and day.
fn date(s: &str) -> Option<(&str, &str, &str)> {
    let b = s.as_bytes();
    let digits = |r: std::ops::Range<usize>| b[r].iter().all(u8::is_ascii_digit);
    (b.len() == 10 && b[4] == b'-' && b[7] == b'-' && digits(0..4) && digits(5..7) && digits(8..10) && b[5] <= b'1' && b[8] <= b'3').then(|| (&s[..4], &s[5..7], &s[8..]))
}

/// `YYYY-MM-DDTHH:MM` (Obsidian's `Tbe`): its date and time.
fn date_time(s: &str) -> Option<(&str, &str)> {
    let (d, t) = s.split_once('T')?;
    let b = t.as_bytes();
    (date(d).is_some() && b.len() == 5 && b[2] == b':' && b[..2].iter().chain(&b[3..]).all(u8::is_ascii_digit) && b[0] <= b'2' && b[3] <= b'5').then_some((d, t))
}

/// A date (or date and time) as Obsidian's date box shows it on this PC: Chromium's
/// `11/22/2026` and `11/22/2026, 10:30 AM`.
/// shortcut: the US order (this PC's `en_US`), read the place's order when Notes runs elsewhere.
pub fn shown_date(s: &str) -> String {
    if let Some((d, t)) = date_time(s) {
        let (h, m) = (t[..2].parse::<u32>().unwrap_or(0), &t[3..]);
        let half = if h < 12 { "AM" } else { "PM" };
        return format!("{}, {:02}:{m} {half}", shown_date(d), if h % 12 == 0 { 12 } else { h % 12 });
    }
    date(s).map_or_else(|| s.to_string(), |(y, m, d)| format!("{m}/{d}/{y}"))
}

/// A value Obsidian can't draw, written as it writes it (`JSON.stringify`).
pub fn json(v: &Value) -> String {
    match v {
        Value::Null => "null".into(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.clone(),
        Value::Text(t) => format!("\"{}\"", t.replace('\\', "\\\\").replace('"', "\\\"")),
        Value::List(items) => format!("[{}]", items.iter().map(json).collect::<Vec<_>>().join(",")),
        Value::Map(keys) => format!("{{{}}}", keys.iter().map(|(k, v)| format!("{}:{}", json(&Value::Text(k.clone())), json(v))).collect::<Vec<_>>().join(",")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(s: &str) -> Value {
        Value::Text(s.into())
    }

    #[test]
    fn reads_the_shapes_pages_hold() {
        let p = read(
            "aliases:\n  - Box Test\n  - \"Second: Name\"\ntags: [a, 'b, c']\nStatus: in-progress # a note\nCount: 42\nDone: true\nEmpty:\nSource: \"[[Test 1 Text]]\"\nNested:\n  a: 1\n  b: [x]\nList at key:\n- one\n- two\nText: |\n  line one\n  line two\n\"Quoted key\": 1.5\n",
        );
        let keys: Vec<&str> = p.iter().map(|p| p.key.as_str()).collect();
        assert_eq!(keys, ["aliases", "tags", "Status", "Count", "Done", "Empty", "Source", "Nested", "List at key", "Text", "Quoted key"]);
        assert_eq!(p[0].value, Value::List(vec![text("Box Test"), text("Second: Name")]));
        assert_eq!(p[1].value, Value::List(vec![text("a"), text("b, c")]));
        assert_eq!(p[2].value, text("in-progress"));
        assert_eq!((&p[3].value, &p[4].value, &p[5].value), (&Value::Number("42".into()), &Value::Bool(true), &Value::Null));
        assert_eq!(p[6].value, text("[[Test 1 Text]]"));
        assert_eq!(json(&p[7].value), r#"{"a":1,"b":["x"]}"#);
        assert_eq!(p[8].value, Value::List(vec![text("one"), text("two")]));
        assert_eq!(p[9].value, text("line one\nline two"));
        assert_eq!(p[10].value, Value::Number("1.5".into()));
    }

    #[test]
    fn kinds_as_obsidian_guesses() {
        let k = |key: &str, yaml: &str| kind(key, &read(&format!("x: {yaml}"))[0].value);
        assert_eq!(k("tags", "a"), Kind::Tags);
        assert_eq!(k("Aliases", "[a]"), Kind::Aliases);
        assert_eq!(k("Created", "2026-11-22"), Kind::Date);
        assert_eq!(k("At", "2026-11-22T10:30"), Kind::DateTime);
        assert_eq!(k("Ver", "1.2.3"), Kind::Text);
        assert_eq!(k("n", "-3.5e2"), Kind::Number);
        assert_eq!(k("b", "false"), Kind::Checkbox);
        assert_eq!(k("l", "[1, two]"), Kind::List);
        assert_eq!(k("m", "{a: 1}"), Kind::Unknown);
        assert_eq!(k("e", ""), Kind::Text);
        assert_eq!(shown_date("2026-11-22"), "11/22/2026");
        assert_eq!(shown_date("2026-11-22T00:05"), "11/22/2026, 12:05 AM");
        assert_eq!(shown_date("2026-11-22T13:30"), "11/22/2026, 01:30 PM");
    }
}
