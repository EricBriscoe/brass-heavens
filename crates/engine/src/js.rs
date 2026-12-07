//! JavaScript values as `JSON.parse` and `JSON.stringify` see them: objects keep their key order,
//! numbers are f64 and print the way JavaScript prints them.

use crate::decimal::js_number_to_string;
use serde::de::{self, Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};
use std::fmt;

#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    /// Keys in insertion order (a later duplicate replaces the value in place, as `JSON.parse` does).
    Obj(Vec<(String, Json)>),
}

impl Json {
    /// `v[key]` on a plain object; None for a missing key or a non-object.
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Obj(kv) => kv.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn get_mut(&mut self, key: &str) -> Option<&mut Json> {
        match self {
            Json::Obj(kv) => kv.iter_mut().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    /// `v[key] = value` on a plain object (no effect on other values).
    pub fn set(&mut self, key: &str, value: Json) {
        if let Json::Obj(kv) = self {
            match kv.iter_mut().find(|(k, _)| k == key) {
                Some(e) => e.1 = value,
                None => kv.push((key.to_string(), value)),
            }
        }
    }

    pub fn is_obj(&self) -> bool {
        matches!(self, Json::Obj(_))
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Json::Num(x) => Some(*x),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&Vec<Json>> {
        match self {
            Json::Arr(a) => Some(a),
            _ => None,
        }
    }

    /// JavaScript truthiness.
    pub fn truthy(&self) -> bool {
        match self {
            Json::Null => false,
            Json::Bool(b) => *b,
            Json::Num(x) => *x != 0.0 && !x.is_nan(),
            Json::Str(s) => !s.is_empty(),
            Json::Arr(_) | Json::Obj(_) => true,
        }
    }
}

fn escape_into(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

fn write_into(out: &mut String, v: &Json, tag_nonfinite: bool) {
    match v {
        Json::Null => out.push_str("null"),
        Json::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Json::Num(x) if x.is_finite() => out.push_str(&js_number_to_string(*x)),
        Json::Num(x) if tag_nonfinite => {
            out.push_str("{\"$n\":\"");
            out.push_str(&js_number_to_string(*x));
            out.push_str("\"}");
        }
        Json::Num(_) => out.push_str("null"),
        Json::Str(s) => escape_into(out, s),
        Json::Arr(a) => {
            out.push('[');
            for (i, x) in a.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_into(out, x, tag_nonfinite);
            }
            out.push(']');
        }
        Json::Obj(kv) => {
            out.push('{');
            for (i, (k, x)) in kv.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                escape_into(out, k);
                out.push(':');
                write_into(out, x, tag_nonfinite);
            }
            out.push('}');
        }
    }
}

/// `JSON.stringify(v)` (non-finite numbers become `null`, as in JavaScript).
pub fn json_string(v: &Json) -> String {
    let mut out = String::new();
    write_into(&mut out, v, false);
    out
}

/// `JSON.stringify` with the save format's replacer: a non-finite number becomes `{"$n":"Infinity"}`.
pub fn json_string_tagged(v: &Json) -> String {
    let mut out = String::new();
    write_into(&mut out, v, true);
    out
}

/// The save format's `JSON.parse` reviver: an object that is exactly `{"$n": "<text>"}` becomes
/// `Number("<text>")` (how saves write Infinity and NaN).
pub fn revive_numbers(v: &mut Json) {
    match v {
        Json::Arr(a) => a.iter_mut().for_each(revive_numbers),
        Json::Obj(kv) => {
            kv.iter_mut().for_each(|(_, x)| revive_numbers(x));
            if let [(k, Json::Str(n))] = kv.as_slice()
                && k == "$n"
            {
                *v = Json::Num(crate::jsmath::string_to_number(n));
            }
        }
        _ => {}
    }
}

/// `JSON.parse(s)`; the error carries serde_json's message.
pub fn parse_json(s: &str) -> Result<Json, String> {
    serde_json::from_str::<Json>(s).map_err(|e| e.to_string())
}

impl<'de> Deserialize<'de> for Json {
    fn deserialize<D: Deserializer<'de>>(de: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = Json;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("JSON")
            }
            fn visit_unit<E: de::Error>(self) -> Result<Json, E> {
                Ok(Json::Null)
            }
            fn visit_bool<E: de::Error>(self, b: bool) -> Result<Json, E> {
                Ok(Json::Bool(b))
            }
            fn visit_i64<E: de::Error>(self, x: i64) -> Result<Json, E> {
                Ok(Json::Num(x as f64))
            }
            fn visit_u64<E: de::Error>(self, x: u64) -> Result<Json, E> {
                Ok(Json::Num(x as f64))
            }
            fn visit_f64<E: de::Error>(self, x: f64) -> Result<Json, E> {
                Ok(Json::Num(x))
            }
            fn visit_str<E: de::Error>(self, s: &str) -> Result<Json, E> {
                Ok(Json::Str(s.to_string()))
            }
            fn visit_string<E: de::Error>(self, s: String) -> Result<Json, E> {
                Ok(Json::Str(s))
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Json, A::Error> {
                let mut out = Vec::new();
                while let Some(x) = seq.next_element::<Json>()? {
                    out.push(x);
                }
                Ok(Json::Arr(out))
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Json, A::Error> {
                let mut out = Json::Obj(Vec::new());
                while let Some((k, v)) = map.next_entry::<String, Json>()? {
                    out.set(&k, v);
                }
                Ok(out)
            }
        }
        de.deserialize_any(V)
    }
}

impl From<&serde_json::Value> for Json {
    fn from(v: &serde_json::Value) -> Self {
        match v {
            serde_json::Value::Null => Json::Null,
            serde_json::Value::Bool(b) => Json::Bool(*b),
            serde_json::Value::Number(n) => Json::Num(n.as_f64().unwrap_or(f64::NAN)),
            serde_json::Value::String(s) => Json::Str(s.clone()),
            serde_json::Value::Array(a) => Json::Arr(a.iter().map(Json::from).collect()),
            serde_json::Value::Object(o) => {
                Json::Obj(o.iter().map(|(k, v)| (k.clone(), Json::from(v))).collect())
            }
        }
    }
}
