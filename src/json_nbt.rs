//! `JsonToNBT`: the data tags of `/summon`, `/give` and `/testforblock`,
//! with its quirks (`[d|D]` also takes a `|` suffix, a list keeps only the
//! entries of its first entry's type, `"[1,2]"` is an int array).

use crate::world::anvil::Nbt;

/// `NBTException`
#[derive(Debug, Clone, PartialEq)]
pub struct NbtError(pub String);

type R<T> = Result<T, NbtError>;

fn err<T>(m: String) -> R<T> {
    Err(NbtError(m))
}

/// `String.trim`
fn trim(s: &str) -> &str {
    s.trim_matches(|c: char| c <= ' ')
}

/// `JsonToNBT.parse`
pub fn parse(s: &str) -> R<Nbt> {
    let s = trim(s);
    if top_tags_count(s)? != 1 {
        return err("Encountered multiple top tags, only one expected".into());
    }
    let any = if s.starts_with('{') {
        name_value("tag", s)?
    } else {
        name_value(&locate_name(s, false)?, &locate_value(s, false)?)?
    };
    Ok(any.parse())
}

enum Any {
    Compound(String, Vec<Any>),
    List(String, Vec<Any>),
    Primitive(String, String),
}

impl Any {
    fn name(&self) -> &str {
        match self {
            Any::Compound(n, _) | Any::List(n, _) | Any::Primitive(n, _) => n,
        }
    }

    fn parse(&self) -> Nbt {
        match self {
            Any::Compound(_, v) => {
                // NBTTagCompound.setTag: a later key replaces an earlier one
                let mut out: Vec<(String, Nbt)> = Vec::new();
                for a in v {
                    let t = a.parse();
                    match out.iter_mut().find(|e| e.0 == a.name()) {
                        Some(e) => e.1 = t,
                        None => out.push((a.name().to_string(), t)),
                    }
                }
                Nbt::Compound(out)
            }
            Any::List(_, v) => {
                // NBTTagList.appendTag: entries of another type are dropped
                let mut kind = 0u8;
                let mut out = Vec::new();
                for a in v {
                    let t = a.parse();
                    if kind == 0 {
                        kind = t.id();
                    } else if kind != t.id() {
                        continue;
                    }
                    out.push(t);
                }
                Nbt::List(kind, out)
            }
            Any::Primitive(_, v) => primitive(v),
        }
    }
}

/// `[-+]?[0-9]+`
fn is_int(s: &str) -> bool {
    let d = s.strip_prefix(['-', '+']).unwrap_or(s);
    !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit())
}

/// `[-+]?[0-9]*\.?[0-9]+`
fn is_decimal(s: &str) -> bool {
    let d = s.strip_prefix(['-', '+']).unwrap_or(s);
    match d.split_once('.') {
        Some((a, b)) => a.bytes().all(|c| c.is_ascii_digit()) && !b.is_empty() && b.bytes().all(|c| c.is_ascii_digit()),
        None => !d.is_empty() && d.bytes().all(|c| c.is_ascii_digit()),
    }
}

/// The value with a one-character suffix out of `set` (`[x|X]`).
fn suffixed<'a>(s: &'a str, set: &[char]) -> Option<&'a str> {
    let c = s.chars().last()?;
    set.contains(&c).then(|| &s[..s.len() - c.len_utf8()])
}

/// `JsonToNBT$Primitive.parse`
fn primitive(v: &str) -> Nbt {
    if let Some(n) = suffixed(v, &['d', '|', 'D']).filter(|n| is_decimal(n)) {
        if let Ok(x) = n.parse::<f64>() {
            return Nbt::Double(x);
        }
    }
    if let Some(n) = suffixed(v, &['f', '|', 'F']).filter(|n| is_decimal(n)) {
        if let Ok(x) = n.parse::<f32>() {
            return Nbt::Float(x);
        }
    }
    let string = |v: &str| Nbt::String(v.replace("\\\"", "\""));
    if let Some(n) = suffixed(v, &['b', '|', 'B']).filter(|n| is_int(n)) {
        return n.parse::<i8>().map_or_else(|_| string(v), Nbt::Byte);
    }
    if let Some(n) = suffixed(v, &['l', '|', 'L']).filter(|n| is_int(n)) {
        return n.parse::<i64>().map_or_else(|_| string(v), Nbt::Long);
    }
    if let Some(n) = suffixed(v, &['s', '|', 'S']).filter(|n| is_int(n)) {
        return n.parse::<i16>().map_or_else(|_| string(v), Nbt::Short);
    }
    if is_int(v) {
        return v.parse::<i32>().map_or_else(|_| string(v), Nbt::Int);
    }
    if is_decimal(v) {
        if let Ok(x) = v.parse::<f64>() {
            return Nbt::Double(x);
        }
    }
    if v.eq_ignore_ascii_case("true") || v.eq_ignore_ascii_case("false") {
        return Nbt::Byte(v.eq_ignore_ascii_case("true") as i8);
    }
    if v.starts_with('[') && v.ends_with(']') {
        if v.len() > 2 {
            let inner = &v[1..v.len() - 1];
            let parts: Vec<&str> = inner.split(',').collect();
            // String.split drops trailing empty strings
            let mut parts = parts;
            while parts.len() > 1 && parts.last() == Some(&"") {
                parts.pop();
            }
            let nums: Result<Vec<i32>, _> = if parts.len() <= 1 {
                trim(inner).parse::<i32>().map(|n| vec![n])
            } else {
                parts.iter().map(|p| trim(p).parse::<i32>()).collect()
            };
            return match nums {
                Ok(n) => Nbt::IntArray(n),
                Err(_) => Nbt::String(v.to_string()),
            };
        }
        return Nbt::IntArray(Vec::new());
    }
    let mut v = v;
    if v.starts_with('"') && v.ends_with('"') && v.len() > 2 {
        v = &v[1..v.len() - 1];
    }
    string(v)
}

/// `topTagsCount`
fn top_tags_count(s: &str) -> R<i32> {
    let b = s.as_bytes();
    let mut n = 0;
    let mut quoted = false;
    let mut stack: Vec<u8> = Vec::new();
    for i in 0..b.len() {
        let c = b[i];
        if c == b'"' {
            if i > 0 && b[i - 1] == b'\\' {
                if !quoted {
                    return err(format!("Illegal use of \\\": {s}"));
                }
            } else {
                quoted = !quoted;
            }
        } else if !quoted {
            if c != b'{' && c != b'[' {
                if c == b'}' && stack.pop() != Some(b'{') {
                    return err(format!("Unbalanced curly brackets {{}}: {s}"));
                }
                if c == b']' && stack.pop() != Some(b'[') {
                    return err(format!("Unbalanced square brackets []: {s}"));
                }
            } else {
                if stack.is_empty() {
                    n += 1;
                }
                stack.push(c);
            }
        }
    }
    if quoted {
        err(format!("Unbalanced quotation: {s}"))
    } else if !stack.is_empty() {
        err(format!("Unbalanced brackets: {s}"))
    } else if n == 0 && !s.is_empty() {
        Ok(1)
    } else {
        Ok(n)
    }
}

/// `\[[-\d|,\s]+\]`
fn is_int_array_text(s: &str) -> bool {
    s.len() > 2
        && s.starts_with('[')
        && s.ends_with(']')
        && s[1..s.len() - 1]
            .chars()
            .all(|c| c == '-' || c.is_ascii_digit() || c == '|' || c == ',' || c.is_whitespace())
}

/// `nameValueToNBT`
fn name_value(name: &str, value: &str) -> R<Any> {
    let mut v = trim(value).to_string();
    top_tags_count(&v)?;
    if v.starts_with('{') {
        if !v.ends_with('}') {
            return err(format!("Unable to locate ending bracket for: {v}"));
        }
        v = v[1..v.len() - 1].to_string();
        let mut list = Vec::new();
        while !v.is_empty() {
            let pair = next_pair(&v, false)?;
            if pair.is_empty() {
                break;
            }
            list.push(name_value(&locate_name(&pair, false)?, &locate_value(&pair, false)?)?);
            if v.len() < pair.len() + 1 {
                break;
            }
            let c = v.as_bytes()[pair.len()];
            if !matches!(c, b',' | b'{' | b'}' | b'[' | b']') {
                return err(format!("Unexpected token '{}' at: {}", c as char, &v[pair.len()..]));
            }
            v = v[pair.len() + 1..].to_string();
        }
        return Ok(Any::Compound(name.to_string(), list));
    }
    if !v.starts_with('[') || is_int_array_text(&v) {
        return Ok(Any::Primitive(name.to_string(), v));
    }
    if !v.ends_with(']') {
        return err(format!("Unable to locate ending bracket for: {v}"));
    }
    v = v[1..v.len() - 1].to_string();
    let mut list = Vec::new();
    while !v.is_empty() {
        let pair = next_pair(&v, true)?;
        if pair.is_empty() {
            // logger.debug: the original loops on with the same text; stop
            break;
        }
        list.push(name_value(&locate_name(&pair, true)?, &locate_value(&pair, true)?)?);
        if v.len() < pair.len() + 1 {
            break;
        }
        let c = v.as_bytes()[pair.len()];
        if !matches!(c, b',' | b'{' | b'}' | b'[' | b']') {
            return err(format!("Unexpected token '{}' at: {}", c as char, &v[pair.len()..]));
        }
        v = v[pair.len() + 1..].to_string();
    }
    Ok(Any::List(name.to_string(), list))
}

/// `nextNameValuePair`
fn next_pair(s: &str, in_list: bool) -> R<String> {
    let b = s.as_bytes();
    let mut colon = next_char_index(s, b':');
    if colon < 0 && !in_list {
        return err(format!("Unable to locate name/value separator for string: {s}"));
    }
    let comma = next_char_index(s, b',');
    if comma >= 0 && comma < colon && !in_list {
        return err(format!("Name error at: {s}"));
    }
    if in_list && (colon < 0 || colon > comma) {
        colon = -1;
    }
    let mut stack: Vec<u8> = Vec::new();
    let mut i = (colon + 1) as usize;
    let (mut quoted, mut quoted_value, mut seen) = (false, false, false);
    let mut end_quote = 0usize;
    while i < b.len() {
        let c = b[i];
        if c == b'"' {
            if i > 0 && b[i - 1] == b'\\' {
                if !quoted {
                    return err(format!("Illegal use of \\\": {s}"));
                }
            } else {
                quoted = !quoted;
                if quoted && !seen {
                    quoted_value = true;
                }
                if !quoted {
                    end_quote = i;
                }
            }
        } else if !quoted {
            if c != b'{' && c != b'[' {
                if c == b'}' && stack.pop() != Some(b'{') {
                    return err(format!("Unbalanced curly brackets {{}}: {s}"));
                }
                if c == b']' && stack.pop() != Some(b'[') {
                    return err(format!("Unbalanced square brackets []: {s}"));
                }
                if c == b',' && stack.is_empty() {
                    return Ok(s[..i].to_string());
                }
            } else {
                stack.push(c);
            }
        }
        if !(c as char).is_whitespace() {
            if !quoted && quoted_value && end_quote != i {
                return Ok(s[..end_quote + 1].to_string());
            }
            seen = true;
        }
        i += 1;
    }
    Ok(s[..i].to_string())
}

/// `locateName`
fn locate_name(s: &str, in_list: bool) -> R<String> {
    let mut s = s;
    if in_list {
        s = trim(s);
        if s.starts_with('{') || s.starts_with('[') {
            return Ok(String::new());
        }
    }
    match s.find(':') {
        Some(i) => Ok(trim(&s[..i]).to_string()),
        None if in_list => Ok(String::new()),
        None => err(format!("Unable to locate name/value separator for string: {s}")),
    }
}

/// `locateValue`
fn locate_value(s: &str, in_list: bool) -> R<String> {
    let mut s = s;
    if in_list {
        s = trim(s);
        if s.starts_with('{') || s.starts_with('[') {
            return Ok(s.to_string());
        }
    }
    match s.find(':') {
        Some(i) => Ok(trim(&s[i + 1..]).to_string()),
        None if in_list => Ok(s.to_string()),
        None => err(format!("Unable to locate name/value separator for string: {s}")),
    }
}

/// `getNextCharIndex`
fn next_char_index(s: &str, ch: u8) -> i32 {
    let b = s.as_bytes();
    let mut quoted = false;
    for i in 0..b.len() {
        let c = b[i];
        if c == b'"' {
            if i == 0 || b[i - 1] != b'\\' {
                quoted = !quoted;
            }
        } else if !quoted {
            if c == ch {
                return i as i32;
            }
            if c == b'{' || c == b'[' {
                return -1;
            }
        }
    }
    -1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_tags_parse_as_the_game_does() {
        let t = parse("{CustomName:\"Bob the Zombie\",IsBaby:1b,Health:5.5f,Equipment:[{id:276},{},{id:\"x\"}],Pos:[1.5d,64d,2d],Arr:[1,2,3]}").unwrap();
        assert_eq!(t.string("CustomName"), Some("Bob the Zombie"));
        assert_eq!(t.get("IsBaby"), Some(&Nbt::Byte(1)));
        assert_eq!(t.get("Health"), Some(&Nbt::Float(5.5)));
        let eq = t.list("Equipment");
        assert_eq!(eq.len(), 3);
        assert_eq!(eq[0].int("id"), Some(276));
        assert_eq!(eq[2].string("id"), Some("x"));
        assert_eq!(t.list("Pos").len(), 3);
        assert_eq!(t.get("Arr"), Some(&Nbt::IntArray(vec![1, 2, 3])));
        // a mixed list keeps the first type only
        let m = parse("{L:[1,\"a\",2]}").unwrap();
        assert_eq!(m.list("L").len(), 2);
        assert_eq!(primitive("2|"), Nbt::Double(2.0));
        assert_eq!(primitive("300b"), Nbt::String("300b".into()));
        assert!(parse("{a:1}{b:2}").is_err());
        assert!(parse("{a:[1}").is_err());
    }
}
