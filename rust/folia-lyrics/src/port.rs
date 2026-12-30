//! Folia's line, cue and enhanced-LRC conversions. No host or network access.
#![forbid(unsafe_code)]
use crate::js;
use regex::Regex;
use serde_json::{Value, json};
use std::sync::LazyLock;

struct Patterns {
    krc: Regex,
    lrc: Regex,
    cue: Regex,
    tag: Regex,
}
static PATTERNS: LazyLock<Result<Patterns, regex::Error>> = LazyLock::new(|| {
    Ok(Patterns {
        krc: Regex::new(r"^\[([0-9]+),([0-9]+)\]([^\r\n\u2028\u2029]*)$")?,
        lrc: Regex::new(r"^\[([0-9]+):([0-9]+(?:\.[0-9]+)?)\]([^\r\n\u2028\u2029]*)$")?,
        cue: Regex::new(r"<([0-9]+),([0-9]+),[0-9]+>([^<]*)")?,
        tag: Regex::new("<[^>]*>")?,
    })
});

fn fix(s: &str) -> String {
    // Node's latin1 encoder truncates each UTF-16 code unit, including surrogate pairs.
    if !s.is_ascii()
        && let Ok(out) = String::from_utf8(s.encode_utf16().map(|c| c as u8).collect())
        && !out.contains(char::REPLACEMENT_CHARACTER)
    {
        return out;
    }
    s.to_owned()
}
fn trim(s: &str) -> &str {
    s.trim_matches(|c: char| c == '\u{feff}' || (c.is_whitespace() && c != '\u{85}'))
}
pub fn fix_mojibake(s: String) -> Result<Value, String> {
    Ok(Value::String(fix(&s)))
}
struct Cue {
    start: f64,
    end: f64,
    value: String,
}
struct Row {
    ms: f64,
    end: f64,
    text: String,
    cues: Vec<Cue>,
}
fn number(s: &str) -> Result<f64, String> {
    s.parse()
        .map_err(|_| "TypeError: invalid timestamp".to_owned())
}
fn rows(raw: &str, structured: bool) -> Result<Vec<Row>, String> {
    let rx = PATTERNS.as_ref().map_err(|e| e.to_string())?;
    let mut rows = Vec::new();
    for line in raw.split('\n').map(trim).filter(|s| s.starts_with('[')) {
        let mut cues = Vec::new();
        let (ms, duration, text) = if let Some(m) = rx.krc.captures(line) {
            let ms = number(&m[1])?;
            let body = &m[3];
            let mut text = String::new();
            if structured {
                for w in rx.cue.captures_iter(body) {
                    let value = w[3].replace('\u{200b}', "");
                    if value.is_empty() {
                        continue;
                    }
                    let start = ms + number(&w[1])?;
                    let end = start + number(&w[2])?.max(10.);
                    text.push_str(&value);
                    cues.push(Cue { start, end, value });
                }
                if text.is_empty() {
                    text = trim(&rx.tag.replace_all(body, "").replace('\u{200b}', "")).to_owned();
                }
            } else {
                if body.contains('<') {
                    for piece in body.split('<') {
                        if let Some((_, t)) = piece.split_once('>') {
                            text.push_str(t)
                        }
                    }
                } else {
                    text.push_str(body)
                }
                text = trim(&text.replace('\u{200b}', "")).to_owned();
            }
            (ms, number(&m[2])?, text)
        } else if let Some(m) = rx.lrc.captures(line) {
            let ms = js::math_round((number(&m[1])? * 60. + number(&m[2])?) * 1000.);
            let text = if structured {
                trim(&m[3].replace('\u{200b}', "")).to_owned()
            } else {
                trim(&m[3]).to_owned()
            };
            (ms, 0., text)
        } else {
            continue;
        };
        if text.is_empty() {
            continue;
        }
        let mut end = (ms + duration).max(ms + 1.);
        if structured {
            if let Some(last) = cues.last() {
                end = end.max(last.end)
            } else {
                cues.push(Cue {
                    start: ms,
                    end,
                    value: text.clone(),
                })
            }
        }
        rows.push(Row {
            ms,
            end,
            text,
            cues,
        });
    }
    // Only unsigned decimals are parsed. Infinity can tie another infinity.
    rows.sort_by(|a, b| a.ms.total_cmp(&b.ms));
    Ok(rows)
}
fn stamp(ms: f64) -> String {
    let minutes = js::number_to_string((ms / 60000.).floor());
    let sec = (ms % 60000.) / 1000.;
    // JS toFixed(2) rounds exact positive decimal ties up. Rust rounds to even.
    // Only odd multiples of 1/8 are both binary-exact and half a centisecond.
    let sec = if matches!(sec.fract(), 0.125 | 0.625) {
        sec.next_up()
    } else {
        sec
    };
    let t = format!("{sec:.2}");
    format!("{minutes:0>2}:{t:0>5}")
}
fn open_line(i: usize, r: &Row) -> Value {
    json!({"index":i,"start":js::number(r.ms),"value":r.text})
}
pub fn parse_lyric_to_lines(raw: String) -> Result<Value, String> {
    Ok(Value::Array(
        rows(&fix(&raw), false)?
            .iter()
            .map(|r| json!({"ms":js::number(r.ms),"text":r.text}))
            .collect(),
    ))
}
pub fn open_subsonic_lrc(raw: String) -> Result<Value, String> {
    Ok(Value::Array(
        rows(&fix(&raw), false)?
            .iter()
            .enumerate()
            .map(|(i, r)| open_line(i, r))
            .collect(),
    ))
}
pub fn lrc_from(raw: String) -> Result<Value, String> {
    Ok(Value::String(
        rows(&fix(&raw), false)?
            .iter()
            .map(|r| format!("[{}]{}", stamp(r.ms), r.text))
            .collect::<Vec<_>>()
            .join("\n"),
    ))
}
pub fn krc_to_structured(raw: String) -> Result<Value, String> {
    let mut line = Vec::new();
    let mut cue_line = Vec::new();
    for (i, r) in rows(&raw, true)?.into_iter().enumerate() {
        line.push(open_line(i, &r));
        let cues: Vec<_> = r
            .cues
            .into_iter()
            .map(|c| json!({"start":js::number(c.start),"end":js::number(c.end),"value":c.value}))
            .collect();
        cue_line.push(json!({"index":i,"start":js::number(r.ms),"end":js::number(r.end),"value":r.text,"cue":cues}));
    }
    Ok(json!({"line":line,"cueLine":cue_line}))
}
pub fn enhanced_lrc_from(raw: String) -> Result<Value, String> {
    let mut result = String::new();
    for r in rows(&raw, true)? {
        if !result.is_empty() {
            result.push('\n')
        }
        result.push_str(&format!("[{}]", stamp(r.ms)));
        for c in r.cues {
            result.push_str(&format!("<{}>", stamp(c.start)));
            result.push_str(&c.value);
        }
    }
    Ok(Value::String(result))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mixed() -> Result<(), String> {
        let r = krc_to_structured("[500,2]<0,1,0>A<10,1,0>B\n[00:00.1]C\n[100,0]D".into())?;
        assert_eq!(r["line"][0]["value"], "C");
        assert_eq!(r["cueLine"][1]["end"], 101);
        assert_eq!(r["cueLine"][2]["end"], 520);
        assert_eq!(r["cueLine"][2]["cue"][0]["end"], 510);
        Ok(())
    }
    #[test]
    fn js_formatting() -> Result<(), String> {
        assert_eq!(stamp(125.), "00:00.13");
        assert_eq!(stamp(59625.), "00:59.63");
        assert_eq!(stamp(59999.), "00:60.00");
        assert_eq!(
            lrc_from("[120,17]T\n[10,30]A".into())?,
            "[00:00.01]A\n[00:00.12]T"
        );
        assert_eq!(fix("Ã©"), "é");
        assert_eq!(
            enhanced_lrc_from("[0,5]<0,1,0>A".into())?,
            "[00:00.00]<00:00.00>A"
        );
        Ok(())
    }
}
