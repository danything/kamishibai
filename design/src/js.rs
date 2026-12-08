//! 数と文字の書き方を、前の TypeScript (JavaScript) の書き方にそろえる小さな道具。
//! SVG・FCPXML・JSON・md の中身が前と同じになるように (数の書き方・四捨五入・UTF-16 の長さ)。

/// JavaScript の `String(n)` と同じ書き方 (整数は小数点なし・-0 は 0・ほかは最短で戻る桁)
pub fn num(n: f64) -> String {
    if n == 0.0 {
        return "0".into();
    }
    if !n.is_finite() {
        return if n.is_nan() {
            "NaN".into()
        } else if n > 0.0 {
            "Infinity".into()
        } else {
            "-Infinity".into()
        };
    }
    if n.fract() == 0.0 && n.abs() < 1e21 {
        return format!("{}", n as i128);
    }
    let a = n.abs();
    if !(1e-6..1e21).contains(&a) {
        // 指数の書き方 (ここで使う値には出てこないが、念のため JS に合わせる)
        let s = format!("{n:e}");
        let (m, e) = s.split_once('e').unwrap_or((&s, "0"));
        let e: i32 = e.parse().unwrap_or(0);
        return format!("{m}e{}{}", if e >= 0 { "+" } else { "-" }, e.abs());
    }
    format!("{n}")
}

/// `Math.round` (0.5 は大きい方へ。-2.5 → -2)
pub fn round(x: f64) -> f64 {
    let f = x.floor();
    if x - f >= 0.5 { f + 1.0 } else { f }
}

/// 小数第 2 位までに丸める (前の `r()`)
pub fn r(n: f64) -> f64 {
    round(n * 100.0) / 100.0
}

/// `Number.prototype.toFixed` (値の正確な 10 進で、半分は大きい方へ)
pub fn fixed(x: f64, d: usize) -> String {
    if !x.is_finite() {
        return num(x);
    }
    let neg = x < 0.0;
    // 正確な 10 進を d + 30 桁まで書き、d 桁目で半分を上げる
    let s = format!("{:.*}", d + 30, x.abs());
    let (int, frac) = s.split_once('.').unwrap_or((&s, ""));
    let mut digits: Vec<u8> = int.bytes().chain(frac.bytes().take(d)).map(|b| b - b'0').collect();
    let up = frac.as_bytes().get(d).is_some_and(|&b| b >= b'5');
    if up {
        let mut i = digits.len();
        loop {
            if i == 0 {
                digits.insert(0, 1);
                break;
            }
            i -= 1;
            if digits[i] == 9 {
                digits[i] = 0;
            } else {
                digits[i] += 1;
                break;
            }
        }
    }
    let n_int = digits.len() - d;
    let mut out = String::new();
    if neg && digits.iter().any(|&v| v != 0) || neg && x != 0.0 {
        out.push('-');
    }
    for v in &digits[..n_int] {
        out.push((b'0' + v) as char);
    }
    if d > 0 {
        out.push('.');
        for v in &digits[n_int..] {
            out.push((b'0' + v) as char);
        }
    }
    out
}

/// `toLocaleString("en-US")` の整数 (3 桁ごとにカンマ)
pub fn locale(n: f64) -> String {
    let i = round(n) as i64;
    let s = i.unsigned_abs().to_string();
    let mut out = String::new();
    for (k, c) in s.chars().enumerate() {
        if k > 0 && (s.len() - k).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if i < 0 { format!("-{out}") } else { out }
}

/// JavaScript の文字列の長さ (UTF-16 の単位)
pub fn len16(s: &str) -> usize {
    s.encode_utf16().count()
}

/// `String.prototype.slice(start, end)` (UTF-16 の単位。負は後ろから)
pub fn slice16(s: &str, start: isize, end: Option<isize>) -> String {
    let u: Vec<u16> = s.encode_utf16().collect();
    let n = u.len() as isize;
    let fix = |v: isize| if v < 0 { (n + v).max(0) } else { v.min(n) } as usize;
    let a = fix(start);
    let b = fix(end.unwrap_or(n));
    if a >= b {
        return String::new();
    }
    String::from_utf16_lossy(&u[a..b])
}

/// バイトの位置 → UTF-16 の位置
pub fn idx16(s: &str, byte: usize) -> usize {
    s[..byte].encode_utf16().count()
}

/// `padStart`
pub fn pad(s: impl std::fmt::Display, n: usize, c: char) -> String {
    let s = s.to_string();
    let l = s.chars().count();
    if l >= n { s } else { format!("{}{s}", c.to_string().repeat(n - l)) }
}

/// JavaScript の `trim()` (空白と改行を両端から外す)
pub fn trim(s: &str) -> &str {
    s.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
}

/// JavaScript の `\s`
pub fn is_space(c: char) -> bool {
    c.is_whitespace() || c == '\u{feff}'
}

/// JSON を JavaScript の `JSON.stringify(v, null, indent)` と同じ形で書く (数は `String(n)` の書き方)
pub fn json(v: &serde_json::Value, indent: usize) -> String {
    let mut out = String::new();
    write_json(&mut out, v, indent, 0);
    out
}

fn write_json(out: &mut String, v: &serde_json::Value, indent: usize, depth: usize) {
    use serde_json::Value;
    let nl = |out: &mut String, d: usize| {
        if indent > 0 {
            out.push('\n');
            out.push_str(&" ".repeat(indent * d));
        }
    };
    match v {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Number(n) => match n.as_f64() {
            Some(f) if n.is_f64() => out.push_str(&num(f)),
            _ => out.push_str(&n.to_string()),
        },
        Value::String(s) => out.push_str(&serde_json::to_string(s).unwrap_or_default()),
        Value::Array(a) => {
            if a.is_empty() {
                out.push_str("[]");
                return;
            }
            out.push('[');
            for (i, x) in a.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                nl(out, depth + 1);
                write_json(out, x, indent, depth + 1);
            }
            nl(out, depth);
            out.push(']');
        }
        Value::Object(o) => {
            if o.is_empty() {
                out.push_str("{}");
                return;
            }
            out.push('{');
            for (i, (k, x)) in o.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                nl(out, depth + 1);
                out.push_str(&serde_json::to_string(k).unwrap_or_default());
                out.push(':');
                if indent > 0 {
                    out.push(' ');
                }
                write_json(out, x, indent, depth + 1);
            }
            nl(out, depth);
            out.push('}');
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers() {
        assert_eq!(num(2.0), "2");
        assert_eq!(num(-0.0), "0");
        assert_eq!(num(1.92), "1.92");
        assert_eq!(num(894.5666666666667), "894.5666666666667");
        assert_eq!(num(0.1 + 0.2), "0.30000000000000004");
        assert_eq!(round(-2.5), -2.0);
        assert_eq!(round(2.5), 3.0);
        assert_eq!(fixed(0.25, 1), "0.3");
        assert_eq!(fixed(1.005, 2), "1.00");
        assert_eq!(fixed(-0.04, 1), "-0.0");
        assert_eq!(fixed(9.96, 1), "10.0");
        assert_eq!(fixed(-16.17, 2), "-16.17");
        assert_eq!(locale(35425.0), "35,425");
        assert_eq!(locale(800.0), "800");
        assert_eq!(slice16("字幕 001", 0, Some(2)), "字幕");
    }

    #[test]
    fn json_like_js() {
        let v = serde_json::json!({"a": 1, "b": [0.5, 2.0], "c": {}, "d": []});
        assert_eq!(json(&v, 1), "{\n \"a\": 1,\n \"b\": [\n  0.5,\n  2\n ],\n \"c\": {},\n \"d\": []\n}");
        assert_eq!(json(&v, 0), "{\"a\":1,\"b\":[0.5,2],\"c\":{},\"d\":[]}");
    }
}
