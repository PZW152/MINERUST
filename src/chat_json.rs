//! `IChatComponent.Serializer` (Gson) for `/tellraw`, and
//! `IChatComponent.getFormattedText`: a component tree becomes text with
//! `§` formatting codes.

use crate::lang::Lang;

/// A JSON value.
#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

impl Json {
    fn get(&self, k: &str) -> Option<&Json> {
        match self {
            Json::Obj(v) => v.iter().rev().find(|e| e.0 == k).map(|e| &e.1),
            _ => None,
        }
    }
}

/// Parses JSON (Gson is lenient about little here that `/tellraw` needs:
/// unquoted keys and single-quoted strings are taken too).
pub fn parse(s: &str) -> Result<Json, String> {
    let b: Vec<char> = s.chars().collect();
    let mut i = 0;
    let v = value(&b, &mut i)?;
    skip(&b, &mut i);
    if i != b.len() {
        return Err(format!("Expected end of input at column {}", i + 1));
    }
    Ok(v)
}

fn skip(b: &[char], i: &mut usize) {
    while *i < b.len() && b[*i].is_whitespace() {
        *i += 1;
    }
}

fn value(b: &[char], i: &mut usize) -> Result<Json, String> {
    skip(b, i);
    let Some(&c) = b.get(*i) else {
        return Err("End of input".into());
    };
    match c {
        '{' => {
            *i += 1;
            let mut v = Vec::new();
            loop {
                skip(b, i);
                if b.get(*i) == Some(&'}') {
                    *i += 1;
                    break;
                }
                let k = match b.get(*i) {
                    Some('"') | Some('\'') => string(b, i)?,
                    _ => bare(b, i)?,
                };
                skip(b, i);
                if b.get(*i) != Some(&':') {
                    return Err(format!("Expected ':' at column {}", *i + 1));
                }
                *i += 1;
                let val = value(b, i)?;
                v.push((k, val));
                skip(b, i);
                match b.get(*i) {
                    Some(',') => *i += 1,
                    Some('}') => {
                        *i += 1;
                        break;
                    }
                    _ => return Err(format!("Unterminated object at column {}", *i + 1)),
                }
            }
            Ok(Json::Obj(v))
        }
        '[' => {
            *i += 1;
            let mut v = Vec::new();
            loop {
                skip(b, i);
                if b.get(*i) == Some(&']') {
                    *i += 1;
                    break;
                }
                v.push(value(b, i)?);
                skip(b, i);
                match b.get(*i) {
                    Some(',') => *i += 1,
                    Some(']') => {
                        *i += 1;
                        break;
                    }
                    _ => return Err(format!("Unterminated array at column {}", *i + 1)),
                }
            }
            Ok(Json::Arr(v))
        }
        '"' | '\'' => Ok(Json::Str(string(b, i)?)),
        _ => {
            let w = bare(b, i)?;
            Ok(match w.as_str() {
                "true" => Json::Bool(true),
                "false" => Json::Bool(false),
                "null" => Json::Null,
                _ => match w.parse::<f64>() {
                    Ok(n) => Json::Num(n),
                    Err(_) => Json::Str(w),
                },
            })
        }
    }
}

fn bare(b: &[char], i: &mut usize) -> Result<String, String> {
    let start = *i;
    while *i < b.len() && !matches!(b[*i], ',' | ':' | '}' | ']' | '{' | '[') && !b[*i].is_whitespace() {
        *i += 1;
    }
    if *i == start {
        return Err(format!("Unexpected character at column {}", start + 1));
    }
    Ok(b[start..*i].iter().collect())
}

fn string(b: &[char], i: &mut usize) -> Result<String, String> {
    let q = b[*i];
    *i += 1;
    let mut out = String::new();
    while let Some(&c) = b.get(*i) {
        *i += 1;
        if c == q {
            return Ok(out);
        }
        if c == '\\' {
            let Some(&e) = b.get(*i) else { break };
            *i += 1;
            match e {
                'n' => out.push('\n'),
                't' => out.push('\t'),
                'r' => out.push('\r'),
                'b' => out.push('\u{8}'),
                'f' => out.push('\u{c}'),
                'u' => {
                    let h: String = b.get(*i..*i + 4).map(|s| s.iter().collect()).unwrap_or_default();
                    *i += 4;
                    if let Some(ch) = u32::from_str_radix(&h, 16).ok().and_then(char::from_u32) {
                        out.push(ch);
                    }
                }
                o => out.push(o),
            }
        } else {
            out.push(c);
        }
    }
    Err("Unterminated string".into())
}

/// `ChatStyle`: unset entries fall back to the parent's.
#[derive(Clone, Copy, Default)]
struct Style {
    color: Option<char>,
    bold: Option<bool>,
    italic: Option<bool>,
    underlined: Option<bool>,
    strikethrough: Option<bool>,
    obfuscated: Option<bool>,
}

impl Style {
    fn of(j: &Json, parent: &Style) -> Style {
        let b = |k: &str, p: Option<bool>| match j.get(k) {
            Some(Json::Bool(v)) => Some(*v),
            _ => p,
        };
        Style {
            color: match j.get("color") {
                Some(Json::Str(c)) => color_code(c).or(parent.color),
                _ => parent.color,
            },
            bold: b("bold", parent.bold),
            italic: b("italic", parent.italic),
            underlined: b("underlined", parent.underlined),
            strikethrough: b("strikethrough", parent.strikethrough),
            obfuscated: b("obfuscated", parent.obfuscated),
        }
    }

    /// `ChatStyle.getFormattingCode`
    fn code(&self) -> String {
        let mut s = String::new();
        if let Some(c) = self.color {
            s.push('\u{a7}');
            s.push(c);
        }
        for (on, k) in [
            (self.bold, 'l'),
            (self.italic, 'o'),
            (self.underlined, 'n'),
            (self.obfuscated, 'k'),
            (self.strikethrough, 'm'),
        ] {
            if on == Some(true) {
                s.push('\u{a7}');
                s.push(k);
            }
        }
        s
    }
}

/// `EnumChatFormatting.getValueByName`
fn color_code(name: &str) -> Option<char> {
    const NAMES: [(&str, char); 16] = [
        ("black", '0'),
        ("dark_blue", '1'),
        ("dark_green", '2'),
        ("dark_aqua", '3'),
        ("dark_red", '4'),
        ("dark_purple", '5'),
        ("gold", '6'),
        ("gray", '7'),
        ("dark_gray", '8'),
        ("blue", '9'),
        ("green", 'a'),
        ("aqua", 'b'),
        ("red", 'c'),
        ("light_purple", 'd'),
        ("yellow", 'e'),
        ("white", 'f'),
    ];
    let n = name.to_lowercase();
    NAMES.iter().find(|e| e.0 == n).map(|e| e.1)
}

/// `IChatComponent.getFormattedText`: each component of the tree, in
/// order, as its style's codes, its own text and a reset.
pub fn formatted(j: &Json, lang: &Lang) -> Result<String, String> {
    let mut out = String::new();
    walk(j, &Style::default(), lang, &mut out)?;
    Ok(out)
}

fn walk(j: &Json, parent: &Style, lang: &Lang, out: &mut String) -> Result<(), String> {
    match j {
        Json::Str(s) => {
            out.push_str(&parent.code());
            out.push_str(s);
            out.push_str("\u{a7}r");
        }
        Json::Num(n) => {
            out.push_str(&parent.code());
            out.push_str(&num(*n));
            out.push_str("\u{a7}r");
        }
        Json::Bool(b) => {
            out.push_str(&parent.code());
            out.push_str(if *b { "true" } else { "false" });
            out.push_str("\u{a7}r");
        }
        // a list: the first is the component, the rest its siblings
        Json::Arr(v) => {
            let Some(first) = v.first() else {
                return Err("Don't know how to turn [] into a Component".into());
            };
            walk(first, parent, lang, out)?;
            let st = match first {
                Json::Obj(_) => Style::of(first, parent),
                _ => *parent,
            };
            for e in &v[1..] {
                walk(e, &st, lang, out)?;
            }
        }
        Json::Obj(_) => {
            let st = Style::of(j, parent);
            let text = if let Some(Json::Str(t)) = j.get("text") {
                t.clone()
            } else if let Some(t) = j.get("text") {
                match t {
                    Json::Num(n) => num(*n),
                    Json::Bool(b) => b.to_string(),
                    _ => String::new(),
                }
            } else if let Some(Json::Str(k)) = j.get("translate") {
                // ChatComponentTranslation: the arguments as plain text in
                // the pattern
                let mut args = Vec::new();
                if let Some(Json::Arr(w)) = j.get("with") {
                    for a in w {
                        let mut t = String::new();
                        walk(a, &Style::default(), lang, &mut t)?;
                        args.push(strip(&t));
                    }
                }
                lang.format_raw(k, &args)
            } else {
                return Err("Don't know how to turn the object into a Component".into());
            };
            out.push_str(&st.code());
            out.push_str(&text);
            out.push_str("\u{a7}r");
            if let Some(Json::Arr(extra)) = j.get("extra") {
                if extra.is_empty() {
                    return Err("Unexpected empty array of components".into());
                }
                for e in extra {
                    walk(e, &st, lang, out)?;
                }
            }
        }
        Json::Null => return Err("Don't know how to turn null into a Component".into()),
    }
    Ok(())
}

fn num(n: f64) -> String {
    if n.fract() == 0.0 && n.abs() < 1e15 {
        format!("{}", n as i64)
    } else {
        format!("{n}")
    }
}

/// `EnumChatFormatting.getTextWithoutFormattingCodes`
fn strip(s: &str) -> String {
    let mut out = String::new();
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c == '\u{a7}' {
            it.next();
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tellraw_components_are_formatted() {
        let lang = Lang::default();
        let j = parse(r#"{"text":"Hi ","color":"red","bold":true,"extra":[{"text":"there","color":"green"},"!"]}"#).unwrap();
        assert_eq!(
            formatted(&j, &lang).unwrap(),
            "\u{a7}c\u{a7}lHi \u{a7}r\u{a7}a\u{a7}lthere\u{a7}r\u{a7}c\u{a7}l!\u{a7}r"
        );
        assert_eq!(formatted(&parse("\"plain\"").unwrap(), &lang).unwrap(), "plain\u{a7}r");
        assert_eq!(formatted(&parse(r#"["a",{"text":"b","italic":true}]"#).unwrap(), &lang).unwrap(), "a\u{a7}r\u{a7}ob\u{a7}r");
        assert!(parse("{\"text\":").is_err());
    }
}
