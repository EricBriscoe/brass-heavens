//! The JavaScript semantics the TypeScript Worker got for free and the Rust port must reproduce:
//! UTF-16 strings, `JSON.parse` / `JSON.stringify` (property order included), `Number(x)`,
//! `String(x)`, `Math.round` and `String.prototype.trim`.
//!
//! Everything here is iterative: `JSON.parse` accepts any nesting depth, and a 256 KB body can nest
//! 130 000 levels deep, far past what recursion on a Wasm stack survives.

use std::collections::HashMap;
use std::fmt::{self, Write as _};

/// A JavaScript string: UTF-16 code units, which may hold lone surrogates (`"\ud800"` in JSON).
#[derive(Clone, Default, PartialEq, Eq, Hash)]
pub struct JsStr(pub Vec<u16>);

/// A JSON value as `JSON.parse` builds it.
#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(JsStr),
    Arr(Arr),
    Obj(Obj),
}

/// An array. Dropped iteratively, so a deeply nested value cannot overflow the stack.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Arr(pub Vec<Json>);

/// An object: own properties in creation order, and how many members its JSON source wrote, repeated
/// keys included (V8 keeps an object written with many off `JSON.stringify`'s fast path).
/// [`Obj::ordered`] gives JavaScript's enumeration order.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Obj(pub Vec<(JsStr, Json)>, pub usize);

/// What JavaScript would have thrown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Throw {
    /// `TypeError: Cannot convert object to primitive value`.
    NoPrimitive,
    /// `RangeError: Maximum call stack size exceeded`.
    StackOverflow,
    /// `RangeError: Invalid time value`, from `toISOString()` of a date out of range.
    InvalidTime,
}

impl Throw {
    pub fn name(self) -> &'static str {
        match self {
            Throw::NoPrimitive => "TypeError",
            Throw::StackOverflow | Throw::InvalidTime => "RangeError",
        }
    }

    pub fn message(self) -> &'static str {
        match self {
            Throw::NoPrimitive => "Cannot convert object to primitive value",
            Throw::StackOverflow => "Maximum call stack size exceeded",
            Throw::InvalidTime => "Invalid time value",
        }
    }
}

impl fmt::Display for Throw {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.name(), self.message())
    }
}

// Where V8 runs out of stack, as measured in the TypeScript Worker under workerd 2026-12-01 (wrangler
// dev): a snapshot or event nested one level deeper than these was answered 500 and nothing stored.
// The depths follow from V8's stack size and frame sizes, so they match that runtime, not every one.

/// How many arrays deep `Array.prototype.join` (behind `String(array)` and `Number(array)`) recurses
/// before it throws `RangeError`: 4040 nested arrays in a snapshot's `reason`, `night`, `age` or
/// `play` were stored, 4041 were not.
pub const JOIN_DEPTH_LIMIT: usize = 4040;

/// How many arrays deep a plain object can sit and still be converted to `"[object Object]"` (its
/// `toString` call needs more stack than one more array): inside 4039 arrays for `String()`, 4038
/// for `Number()`, which starts a little deeper.
const JOIN_OBJECT_DEPTH_STRING: usize = 4039;
const JOIN_OBJECT_DEPTH_NUMBER: usize = 4038;

/// `JSON.stringify` serializes on V8's iterative fast path unless some object in the value has an
/// array-index key, a `toJSON` key, or was written with this many members (repeats count). Then V8
/// starts over on its recursive path, which needs stack for every non-empty array and object.
pub const STRINGIFY_FAST_MEMBERS: usize = 128;

/// How many non-empty arrays and objects deep the recursive `JSON.stringify` can go: 5024 in all
/// mixes of the two were stored, 5025 were not.
pub const STRINGIFY_DEPTH_LIMIT: usize = 5024;

/// JavaScript's WhiteSpace and LineTerminator code points, as `trim()` and `Number()` strip them.
fn is_js_space(u: u16) -> bool {
    matches!(u, 0x09..=0x0d | 0x20 | 0xa0 | 0x1680 | 0x2000..=0x200a | 0x2028 | 0x2029 | 0x202f | 0x205f | 0x3000 | 0xfeff)
}

fn trim_units(u: &[u16]) -> &[u16] {
    let start = u.iter().position(|&c| !is_js_space(c)).unwrap_or(u.len());
    let end = u
        .iter()
        .rposition(|&c| !is_js_space(c))
        .map_or(start, |i| i + 1);
    &u[start..end]
}

impl JsStr {
    pub fn new(s: &str) -> JsStr {
        JsStr(s.encode_utf16().collect())
    }

    /// `.length`.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// `.slice(0, n)`.
    pub fn prefix(&self, n: usize) -> JsStr {
        JsStr(self.0[..n.min(self.0.len())].to_vec())
    }

    /// `.trim()`.
    pub fn trim(&self) -> JsStr {
        JsStr(trim_units(&self.0).to_vec())
    }

    /// The same string in UTF-8, unless it holds a lone surrogate.
    pub fn to_utf8(&self) -> Option<String> {
        String::from_utf16(&self.0).ok()
    }

    pub fn is(&self, s: &str) -> bool {
        self.0.iter().copied().eq(s.encode_utf16())
    }
}

impl fmt::Debug for JsStr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", String::from_utf16_lossy(&self.0))
    }
}

/// The value of a canonical array index ("0" to "4294967294"), which objects enumerate first.
fn array_index(k: &JsStr) -> Option<u32> {
    let u = &k.0;
    if u.is_empty() || u.len() > 10 || (u.len() > 1 && u[0] == u16::from(b'0')) {
        return None;
    }
    let mut n: u64 = 0;
    for &c in u {
        if !(u16::from(b'0')..=u16::from(b'9')).contains(&c) {
            return None;
        }
        n = n * 10 + u64::from(c - u16::from(b'0'));
    }
    u32::try_from(n).ok().filter(|&n| n != u32::MAX)
}

impl Json {
    fn is_container(&self) -> bool {
        matches!(self, Json::Arr(_) | Json::Obj(_))
    }
}

impl Obj {
    /// An object with these properties, as code (not `JSON.parse`) builds it.
    pub fn new(props: Vec<(JsStr, Json)>) -> Obj {
        let n = props.len();
        Obj(props, n)
    }

    /// The value of an own property.
    pub fn get(&self, key: &str) -> Option<&Json> {
        self.0.iter().find(|(k, _)| k.is(key)).map(|(_, v)| v)
    }

    /// Moves an own property's value out, leaving `null` behind.
    pub fn take(&mut self, key: &str) -> Option<Json> {
        let i = self.0.iter().position(|(k, _)| k.is(key))?;
        Some(std::mem::replace(&mut self.0[i].1, Json::Null))
    }

    /// Own properties in JavaScript's order: array indices ascending, then the rest as created.
    pub fn ordered(&self) -> Vec<&(JsStr, Json)> {
        let mut indices = Vec::new();
        let mut rest = Vec::new();
        for (i, (k, _)) in self.0.iter().enumerate() {
            match array_index(k) {
                Some(n) => indices.push((n, i)),
                None => rest.push(i),
            }
        }
        indices.sort_unstable();
        indices
            .into_iter()
            .map(|(_, i)| i)
            .chain(rest)
            .map(|i| &self.0[i])
            .collect()
    }
}

/// Drops nested values from a heap worklist instead of the call stack.
fn drop_all(mut pending: Vec<Json>) {
    while let Some(v) = pending.pop() {
        match v {
            Json::Arr(mut a) => pending.append(&mut a.0),
            Json::Obj(mut o) => pending.extend(o.0.drain(..).map(|(_, v)| v)),
            _ => {}
        }
    }
}

impl Drop for Arr {
    fn drop(&mut self) {
        if self.0.iter().any(Json::is_container) {
            drop_all(std::mem::take(&mut self.0));
        }
    }
}

impl Drop for Obj {
    fn drop(&mut self) {
        if self.0.iter().any(|(_, v)| v.is_container()) {
            drop_all(self.0.drain(..).map(|(_, v)| v).collect());
        }
    }
}

/// An object under construction. `JSON.parse` keeps a repeated key where it first appeared, with
/// the last value; large objects get a hash index so that stays linear.
#[derive(Default)]
struct ObjBuilder {
    entries: Vec<(JsStr, Json)>,
    index: Option<HashMap<JsStr, usize>>,
    written: usize,
}

impl ObjBuilder {
    fn insert(&mut self, k: JsStr, v: Json) {
        self.written += 1;
        let found = match &self.index {
            Some(index) => index.get(&k).copied(),
            None => self.entries.iter().position(|(e, _)| *e == k),
        };
        if let Some(i) = found {
            self.entries[i].1 = v;
            return;
        }
        if let Some(index) = &mut self.index {
            index.insert(k.clone(), self.entries.len());
        }
        self.entries.push((k, v));
        if self.index.is_none() && self.entries.len() > 16 {
            self.index = Some(
                self.entries
                    .iter()
                    .enumerate()
                    .map(|(i, (k, _))| (k.clone(), i))
                    .collect(),
            );
        }
    }
}

enum Frame {
    Arr(Vec<Json>),
    Obj(ObjBuilder, JsStr),
}

struct Parser<'a> {
    src: &'a str,
    b: &'a [u8],
    i: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<u8> {
        self.b.get(self.i).copied()
    }

    fn bump(&mut self) -> Option<u8> {
        let c = self.peek()?;
        self.i += 1;
        Some(c)
    }

    fn eat(&mut self, c: u8) -> bool {
        let hit = self.peek() == Some(c);
        if hit {
            self.i += 1;
        }
        hit
    }

    fn ws(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.i += 1;
        }
    }

    fn literal(&mut self, word: &str) -> Option<()> {
        self.b[self.i..]
            .starts_with(word.as_bytes())
            .then(|| self.i += word.len())
    }

    /// One or more digits.
    fn digits(&mut self) -> Option<()> {
        let start = self.i;
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.i += 1;
        }
        (self.i > start).then_some(())
    }

    fn number(&mut self) -> Option<f64> {
        let start = self.i;
        self.eat(b'-');
        match self.bump()? {
            b'0' => {}
            b'1'..=b'9' => {
                let _ = self.digits();
            }
            _ => return None,
        }
        if self.eat(b'.') {
            self.digits()?;
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.i += 1;
            if !self.eat(b'+') {
                self.eat(b'-');
            }
            self.digits()?;
        }
        // The grammar above is a subset of Rust's float syntax, which rounds the same way.
        self.src[start..self.i].parse().ok()
    }

    fn hex4(&mut self) -> Option<u16> {
        let mut u = 0u16;
        for _ in 0..4 {
            let d = char::from(self.bump()?).to_digit(16)?;
            u = u << 4 | d as u16;
        }
        Some(u)
    }

    fn string(&mut self) -> Option<JsStr> {
        self.i += 1; // the opening quote
        let mut out = Vec::new();
        loop {
            let start = self.i;
            while matches!(self.peek(), Some(c) if c != b'"' && c != b'\\' && c >= 0x20) {
                self.i += 1;
            }
            out.extend(self.src[start..self.i].encode_utf16());
            match self.bump()? {
                b'"' => return Some(JsStr(out)),
                b'\\' => out.push(match self.bump()? {
                    b'"' => 0x22,
                    b'\\' => 0x5c,
                    b'/' => 0x2f,
                    b'b' => 0x08,
                    b'f' => 0x0c,
                    b'n' => 0x0a,
                    b'r' => 0x0d,
                    b't' => 0x09,
                    b'u' => self.hex4()?,
                    _ => return None,
                }),
                _ => return None, // an unescaped control character
            }
        }
    }

    /// A member name and its colon.
    fn key(&mut self) -> Option<JsStr> {
        if self.peek() != Some(b'"') {
            return None;
        }
        let k = self.string()?;
        self.ws();
        if !self.eat(b':') {
            return None;
        }
        self.ws();
        Some(k)
    }

    fn run(mut self) -> Option<Json> {
        let mut stack: Vec<Frame> = Vec::new();
        self.ws();
        'value: loop {
            let mut v = match self.peek()? {
                b'[' => {
                    self.i += 1;
                    self.ws();
                    if self.eat(b']') {
                        Json::Arr(Arr::default())
                    } else {
                        stack.push(Frame::Arr(Vec::new()));
                        continue 'value;
                    }
                }
                b'{' => {
                    self.i += 1;
                    self.ws();
                    if self.eat(b'}') {
                        Json::Obj(Obj::default())
                    } else {
                        let k = self.key()?;
                        stack.push(Frame::Obj(ObjBuilder::default(), k));
                        continue 'value;
                    }
                }
                b'"' => Json::Str(self.string()?),
                b't' => self.literal("true").map(|()| Json::Bool(true))?,
                b'f' => self.literal("false").map(|()| Json::Bool(false))?,
                b'n' => self.literal("null").map(|()| Json::Null)?,
                b'-' | b'0'..=b'9' => Json::Num(self.number()?),
                _ => return None,
            };
            // A value is complete: hand it to its container, closing containers as they end.
            loop {
                self.ws();
                match stack.last_mut() {
                    None => return (self.i == self.b.len()).then_some(v),
                    Some(Frame::Arr(items)) => {
                        items.push(v);
                        match self.bump()? {
                            b',' => {
                                self.ws();
                                continue 'value;
                            }
                            b']' => match stack.pop() {
                                Some(Frame::Arr(items)) => v = Json::Arr(Arr(items)),
                                _ => return None,
                            },
                            _ => return None,
                        }
                    }
                    Some(Frame::Obj(obj, key)) => {
                        obj.insert(std::mem::take(key), v);
                        match self.bump()? {
                            b',' => {
                                self.ws();
                                *key = self.key()?;
                                continue 'value;
                            }
                            b'}' => match stack.pop() {
                                Some(Frame::Obj(obj, _)) => {
                                    v = Json::Obj(Obj(obj.entries, obj.written));
                                }
                                _ => return None,
                            },
                            _ => return None,
                        }
                    }
                }
            }
        }
    }
}

/// `JSON.parse(src)`, or `None` where it throws `SyntaxError`.
pub fn parse(src: &str) -> Option<Json> {
    Parser {
        src,
        b: src.as_bytes(),
        i: 0,
    }
    .run()
}

/// `JSON.stringify` of a string (well-formed: lone surrogates are escaped).
pub fn quote(s: &JsStr, out: &mut String) {
    out.push('"');
    for c in char::decode_utf16(s.0.iter().copied()) {
        match c {
            Ok('"') => out.push_str("\\\""),
            Ok('\\') => out.push_str("\\\\"),
            Ok('\u{8}') => out.push_str("\\b"),
            Ok('\u{c}') => out.push_str("\\f"),
            Ok('\n') => out.push_str("\\n"),
            Ok('\r') => out.push_str("\\r"),
            Ok('\t') => out.push_str("\\t"),
            Ok(c) if c < ' ' => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            Ok(c) => out.push(c),
            Err(e) => {
                let _ = write!(out, "\\u{:04x}", e.unpaired_surrogate());
            }
        }
    }
    out.push('"');
}

enum Open<'a> {
    Arr(std::slice::Iter<'a, Json>, bool),
    Obj(std::vec::IntoIter<&'a (JsStr, Json)>, bool),
}

/// `JSON.stringify(v)` of a value too shallow to run out of stack.
pub fn stringify(v: &Json) -> String {
    write_json(String::new(), Vec::new(), Some(v))
}

/// Whether V8 would serialize `v` on its recursive path (see [`STRINGIFY_FAST_MEMBERS`]).
pub fn stringify_is_recursive(v: &Json) -> bool {
    stringify_shape(v).0
}

/// Whether some object leaves the fast path, and the most non-empty containers on one path.
fn stringify_shape(v: &Json) -> (bool, usize) {
    let (mut recursive, mut deepest) = (false, 0);
    let mut pending = vec![(v, 0)];
    while let Some((v, depth)) = pending.pop() {
        match v {
            Json::Arr(a) if !a.0.is_empty() => {
                deepest = deepest.max(depth + 1);
                pending.extend(a.0.iter().map(|x| (x, depth + 1)));
            }
            Json::Obj(o) if !o.0.is_empty() => {
                deepest = deepest.max(depth + 1);
                recursive |= o.1 >= STRINGIFY_FAST_MEMBERS
                    || o.0
                        .iter()
                        .any(|(k, _)| k.is("toJSON") || array_index(k).is_some());
                pending.extend(o.0.iter().map(|(_, x)| (x, depth + 1)));
            }
            _ => {}
        }
    }
    (recursive, deepest)
}

/// `JSON.stringify(v)`, or the `RangeError` V8 throws when `v` takes the recursive path and nests
/// deeper than [`STRINGIFY_DEPTH_LIMIT`].
pub fn stringify_checked(v: &Json) -> Result<String, Throw> {
    match stringify_shape(v) {
        (true, deepest) if deepest > STRINGIFY_DEPTH_LIMIT => Err(Throw::StackOverflow),
        _ => Ok(stringify(v)),
    }
}

/// `JSON.stringify(o)` for an object.
pub fn stringify_obj(o: &Obj) -> String {
    write_json(
        "{".into(),
        vec![Open::Obj(o.ordered().into_iter(), false)],
        None,
    )
}

fn write_json<'a>(mut out: String, mut stack: Vec<Open<'a>>, mut next: Option<&'a Json>) -> String {
    loop {
        match next.take() {
            Some(Json::Null) => out.push_str("null"),
            Some(Json::Bool(b)) => out.push_str(if *b { "true" } else { "false" }),
            Some(Json::Num(x)) if x.is_finite() => out.push_str(&number_to_string(*x)),
            Some(Json::Num(_)) => out.push_str("null"),
            Some(Json::Str(s)) => quote(s, &mut out),
            Some(Json::Arr(a)) => {
                out.push('[');
                stack.push(Open::Arr(a.0.iter(), false));
            }
            Some(Json::Obj(o)) => {
                out.push('{');
                stack.push(Open::Obj(o.ordered().into_iter(), false));
            }
            None => {}
        }
        match stack.last_mut() {
            None => return out,
            Some(Open::Arr(items, started)) => match items.next() {
                Some(x) => {
                    if std::mem::replace(started, true) {
                        out.push(',');
                    }
                    next = Some(x);
                }
                None => {
                    out.push(']');
                    stack.pop();
                }
            },
            Some(Open::Obj(entries, started)) => match entries.next() {
                Some((k, x)) => {
                    if std::mem::replace(started, true) {
                        out.push(',');
                    }
                    quote(k, &mut out);
                    out.push(':');
                    next = Some(x);
                }
                None => {
                    out.push('}');
                    stack.pop();
                }
            },
        }
    }
}

/// `String(v)` for anything but an array (which joins) and `null` (which depends on context).
fn push_scalar(v: &Json, out: &mut Vec<u16>) -> Result<(), Throw> {
    match v {
        Json::Bool(b) => out.extend(if *b { "true" } else { "false" }.encode_utf16()),
        Json::Num(x) => out.extend(number_to_string(*x).encode_utf16()),
        Json::Str(s) => out.extend_from_slice(&s.0),
        // ToPrimitive finds no callable `toString` / `valueOf` once an own property shadows `toString`.
        Json::Obj(o) if o.get("toString").is_some() => return Err(Throw::NoPrimitive),
        Json::Obj(_) => out.extend("[object Object]".encode_utf16()),
        Json::Null | Json::Arr(_) => {}
    }
    Ok(())
}

/// `Array.prototype.join(",")`, recursing the way V8 does (nulls print empty) but on the heap; a
/// plain object deeper than `object_depth` arrays runs out of stack.
fn join(a: &Arr, out: &mut Vec<u16>, object_depth: usize) -> Result<(), Throw> {
    let mut stack = vec![(a.0.iter(), false)];
    while let Some((items, started)) = stack.last_mut() {
        let Some(x) = items.next() else {
            stack.pop();
            continue;
        };
        if std::mem::replace(started, true) {
            out.push(u16::from(b','));
        }
        match x {
            Json::Arr(inner) => {
                if stack.len() >= JOIN_DEPTH_LIMIT {
                    return Err(Throw::StackOverflow);
                }
                stack.push((inner.0.iter(), false));
            }
            Json::Obj(_) if stack.len() > object_depth => return Err(Throw::StackOverflow),
            other => push_scalar(other, out)?,
        }
    }
    Ok(())
}

/// `String(v)`.
pub fn to_string(v: &Json) -> Result<JsStr, Throw> {
    convert(v, JOIN_OBJECT_DEPTH_STRING)
}

fn convert(v: &Json, object_depth: usize) -> Result<JsStr, Throw> {
    let mut out = Vec::new();
    match v {
        Json::Null => out.extend("null".encode_utf16()),
        Json::Arr(a) => join(a, &mut out, object_depth)?,
        other => push_scalar(other, &mut out)?,
    }
    Ok(JsStr(out))
}

/// `Number(v)`; `None` is `undefined`.
pub fn to_number(v: Option<&Json>) -> Result<f64, Throw> {
    Ok(match v {
        None => f64::NAN,
        Some(Json::Null) => 0.0,
        Some(Json::Bool(b)) => f64::from(u8::from(*b)),
        Some(Json::Num(x)) => *x,
        Some(Json::Str(s)) => string_to_number(s),
        Some(other) => string_to_number(&convert(other, JOIN_OBJECT_DEPTH_NUMBER)?),
    })
}

/// `new Date(t).toISOString().slice(0, 10)`: the UTC day of a time value in milliseconds.
pub fn iso_day(t: f64) -> Result<String, Throw> {
    // TimeClip: 8.64e15 ms either side of the epoch, whole milliseconds.
    if !t.is_finite() || t.abs() > 8.64e15 {
        return Err(Throw::InvalidTime);
    }
    let (y, m, d) = civil_from_days((t.trunc() as i64).div_euclid(86_400_000));
    let year = match y {
        0..=9999 => format!("{y:04}"),
        10_000.. => format!("+{y:06}"),
        _ => format!("-{:06}", -y),
    };
    Ok(format!("{year}-{m:02}-{d:02}").chars().take(10).collect())
}

/// The proleptic Gregorian date of a day count from 1970-01-01 (Hinnant's `civil_from_days`).
fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// A `0x` / `0o` / `0b` literal's digits, rounded to the nearest double (ties to even).
fn radix_to_number(digits: &[u8], radix: u32) -> f64 {
    let width = radix.trailing_zeros();
    let (mut top, mut bits, mut sticky) = (0u64, 0u32, false);
    for &c in digits {
        let Some(d) = char::from(c).to_digit(radix) else {
            return f64::NAN;
        };
        for shift in (0..width).rev() {
            let bit = u64::from(d >> shift & 1);
            if bits == 0 && bit == 0 {
                continue; // leading zeros
            }
            if bits < 64 {
                top = top << 1 | bit;
            } else {
                sticky |= bit == 1;
            }
            bits = bits.saturating_add(1);
        }
    }
    if bits <= 53 {
        return top as f64;
    }
    let held = bits.min(64);
    let shift = held - 53;
    let mut mantissa = top >> shift;
    let half = 1u64 << (shift - 1);
    let rest = top & ((1u64 << shift) - 1);
    if rest > half || (rest == half && (sticky || mantissa & 1 == 1)) {
        mantissa += 1;
    }
    let exp = i32::try_from(bits - 53).unwrap_or(i32::MAX);
    mantissa as f64 * 2f64.powi(exp)
}

/// `Number(s)` for a string.
pub fn string_to_number(s: &JsStr) -> f64 {
    let t = trim_units(&s.0);
    if t.is_empty() {
        return 0.0;
    }
    if t.iter().any(|&u| u > 0x7f) {
        return f64::NAN;
    }
    let a: String = t.iter().map(|&u| char::from(u as u8)).collect();
    let b = a.as_bytes();
    if b.len() > 2 && b[0] == b'0' {
        let radix = match b[1] {
            b'x' | b'X' => 16,
            b'o' | b'O' => 8,
            b'b' | b'B' => 2,
            _ => 0,
        };
        if radix != 0 {
            return radix_to_number(&b[2..], radix);
        }
    }
    let (sign, unsigned) = match b[0] {
        b'-' => (-1.0, &a[1..]),
        b'+' => (1.0, &a[1..]),
        _ => (1.0, &a[..]),
    };
    if unsigned == "Infinity" {
        return sign * f64::INFINITY;
    }
    // Past the sign, Rust's float grammar is JavaScript's decimal one, plus inf / nan words.
    if !unsigned.starts_with(|c: char| c.is_ascii_digit() || c == '.') {
        return f64::NAN;
    }
    a.parse().unwrap_or(f64::NAN)
}

/// The significant digits of a positive double's exact decimal value, when there are few enough
/// (at most 18 matter) that it can sit exactly halfway between two shortest outputs.
fn exact_digits(x: f64) -> Option<String> {
    let bits = x.to_bits();
    let biased = ((bits >> 52) & 0x7ff) as i32;
    let fraction = bits & ((1u64 << 52) - 1);
    let (mut m, mut e) = if biased == 0 {
        (fraction, -1074)
    } else {
        (fraction | 1 << 52, biased - 1075)
    };
    if m == 0 {
        return None;
    }
    let zeros = m.trailing_zeros();
    m >>= zeros;
    e += zeros as i32;
    // x = m·2^e with m odd: m·2^e (e ≥ 0) or m·5^-e (e < 0) holds its digits. Past these bounds
    // there are more than 18 of them. Digits ending in zeros never make a tie: the two neighbours
    // would be 10^z apart with z ≤ e, and two outputs that far apart cannot both read back as x.
    let v = match e {
        0..=74 => u128::from(m) << e,
        -27..=-1 => u128::from(m) * 5u128.pow(e.unsigned_abs()),
        _ => return None,
    };
    Some(v.to_string())
}

/// `"129"` → `"130"`, or `None` when the carry adds a digit.
fn increment(digits: &str) -> Option<String> {
    let mut d = digits.as_bytes().to_vec();
    for i in (0..d.len()).rev() {
        if d[i] < b'9' {
            d[i] += 1;
            return String::from_utf8(d).ok();
        }
        d[i] = b'0';
    }
    None
}

/// ECMAScript's digits s and exponent n for x > 0 (x = 0.s × 10^n): the fewest digits that read back
/// as x, the closest to x among those, and on an exact tie the even one. Rust's shortest output is
/// the same, except that it breaks exact ties upward (94253725651651.625 → …63, where V8 has …62).
fn shortest_digits(x: f64) -> (String, i32) {
    let sci = format!("{x:e}");
    let (mantissa, exp) = sci.split_once('e').unwrap_or((&sci, "0"));
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    let n = exp.parse::<i32>().unwrap_or(0) + 1;
    if let Some(exact) = exact_digits(x)
        && exact.len() == digits.len() + 1
        && exact.ends_with('5')
    {
        let low = exact[..digits.len()].to_string();
        let even = if low.ends_with(['0', '2', '4', '6', '8']) {
            Some(low)
        } else {
            increment(&low)
        };
        if let Some(even) = even
            && even != digits
            && !even.ends_with('0')
            && format!("0.{even}e{n}").parse::<f64>() == Ok(x)
        {
            return (even, n);
        }
    }
    (digits, n)
}

/// `String(x)` for a number.
pub fn number_to_string(x: f64) -> String {
    if x.is_nan() {
        return "NaN".into();
    }
    if x == 0.0 {
        return "0".into();
    }
    let mut out = String::new();
    if x < 0.0 {
        out.push('-');
    }
    let x = x.abs();
    if x.is_infinite() {
        out.push_str("Infinity");
        return out;
    }
    let (digits, n) = shortest_digits(x);
    let k = digits.len() as i32;
    if k <= n && n <= 21 {
        out.push_str(&digits);
        out.extend(std::iter::repeat_n('0', (n - k) as usize));
    } else if 0 < n && n <= 21 {
        out.push_str(&digits[..n as usize]);
        out.push('.');
        out.push_str(&digits[n as usize..]);
    } else if -6 < n && n <= 0 {
        out.push_str("0.");
        out.extend(std::iter::repeat_n('0', (-n) as usize));
        out.push_str(&digits);
    } else {
        out.push_str(&digits[..1]);
        if k > 1 {
            out.push('.');
            out.push_str(&digits[1..]);
        }
        let _ = write!(out, "e{}{}", if n > 0 { '+' } else { '-' }, (n - 1).abs());
    }
    out
}

/// `Math.round(x)`: halves round up, and the sign of zero survives.
pub fn math_round(x: f64) -> f64 {
    if !x.is_finite() || x == 0.0 {
        return x;
    }
    let floor = x.floor();
    // Exact: x and its floor are within one of each other.
    let r = if x - floor >= 0.5 { floor + 1.0 } else { floor };
    if r == 0.0 && x < 0.0 { -0.0 } else { r }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(x: &str) -> JsStr {
        JsStr::new(x)
    }

    fn units(u: &[u16]) -> JsStr {
        JsStr(u.to_vec())
    }

    fn roundtrip(src: &str) -> Option<String> {
        parse(src).map(|v| stringify(&v))
    }

    #[test]
    fn strings_count_utf16_units() {
        assert_eq!(s("héllo").len(), 5);
        assert_eq!(s("🎡x").len(), 3);
        assert_eq!(s("🎡x").prefix(1), units(&[0xd83c]));
        assert_eq!(s("abc").prefix(10), s("abc"));
        assert_eq!(units(&[0xd83c]).to_utf8(), None);
        assert_eq!(s("🎡").to_utf8().as_deref(), Some("🎡"));
        assert!(s("player").is("player"));
        assert!(!s("player").is("players"));
    }

    #[test]
    fn trim_uses_javascript_white_space() {
        assert_eq!(s(" \t\n\r\u{b}\u{c}\u{a0}\u{feff}\u{2028}\u{2029}\u{3000}\u{2000}\u{200a}\u{202f}\u{205f}\u{1680} x y \u{a0}").trim(), s("x y"));
        // U+0085 and U+180E are not JavaScript white space, though Rust's trim removes U+0085.
        assert_eq!(s("\u{85}x\u{180e}").trim(), s("\u{85}x\u{180e}"));
        assert_eq!(s("   ").trim(), s(""));
    }

    #[test]
    fn parse_accepts_exactly_json() {
        for ok in [
            "0",
            "-0",
            "1.5e3",
            "1E+2",
            "-1e-2",
            "\"\"",
            "true",
            "false",
            "null",
            " [ 1 , {\"a\" : [ ] } ] ",
            "{}",
            "[]",
            "\t\n\r 7 ",
            "1e400",
            "123456789012345678901234567890",
        ] {
            assert!(parse(ok).is_some(), "{ok:?} should parse");
        }
        for bad in [
            "",
            " ",
            "01",
            "-",
            "+1",
            ".5",
            "1.",
            "1e",
            "1e+",
            "--1",
            "0x10",
            "NaN",
            "Infinity",
            "tru",
            "nul",
            "[1,]",
            "{\"a\":1,}",
            "{a:1}",
            "{'a':1}",
            "[1 2]",
            "\"a",
            "\"\\x\"",
            "\"\\u12\"",
            "\"\\u12G4\"",
            "\"\t\"",
            "\"\u{1}\"",
            "1 2",
            "[",
            "{\"a\"}",
            "{\"a\" 1}",
            "\u{feff}1",
            "\u{a0}1",
            "[1]]",
            "//",
            "{\"a\":1}x",
        ] {
            assert!(parse(bad).is_none(), "{bad:?} should not parse");
        }
    }

    #[test]
    fn parse_reads_values() {
        assert_eq!(parse("-0"), Some(Json::Num(-0.0)));
        assert!(matches!(parse("-0"), Some(Json::Num(x)) if x.is_sign_negative()));
        assert_eq!(parse("1e400"), Some(Json::Num(f64::INFINITY)));
        assert_eq!(parse("0.1"), Some(Json::Num(0.1)));
        assert_eq!(
            parse(r#""a\"\\\/\b\f\n\r\tz\u00e9\uD83C\udfA1\ud800""#),
            Some(Json::Str(JsStr(
                [&[
                    0x61u16, 0x22, 0x5c, 0x2f, 8, 12, 10, 13, 9, 0x7a, 0xe9, 0xd83c, 0xdfa1, 0xd800
                ][..]]
                .concat()
            )))
        );
        assert_eq!(parse("\"🎡é\""), Some(Json::Str(s("🎡é"))));
    }

    #[test]
    fn duplicate_keys_keep_the_first_position_and_the_last_value() {
        assert_eq!(
            roundtrip(r#"{"a":1,"b":2,"a":3}"#).as_deref(),
            Some(r#"{"a":3,"b":2}"#)
        );
        let many: Vec<String> = (0..40).map(|n| format!("\"k{}\":{n}", n % 20)).collect();
        let expected: Vec<String> = (0..20).map(|n| format!("\"k{n}\":{}", n + 20)).collect();
        assert_eq!(
            roundtrip(&format!("{{{}}}", many.join(","))),
            Some(format!("{{{}}}", expected.join(",")))
        );
    }

    #[test]
    fn array_index_keys_enumerate_first_in_numeric_order() {
        assert_eq!(
            roundtrip(
                r#"{"1":1,"a":2,"0":3,"01":4,"4294967294":5,"4294967295":6,"-0":7,"10":8,"2":9}"#
            )
            .as_deref(),
            Some(r#"{"0":3,"1":1,"2":9,"10":8,"4294967294":5,"a":2,"01":4,"4294967295":6,"-0":7}"#)
        );
        assert_eq!(
            roundtrip(r#"{"__proto__":{"a":1}}"#).as_deref(),
            Some(r#"{"__proto__":{"a":1}}"#)
        );
    }

    #[test]
    fn stringify_matches_javascript() {
        assert_eq!(
            roundtrip("[1.0,1e21,1e-7,-0,1e400,0.1,123456789012345678901234567890,5e-324]")
                .as_deref(),
            Some("[1,1e+21,1e-7,0,null,0.1,1.2345678901234568e+29,5e-324]")
        );
        assert_eq!(
            roundtrip(r#""\u0000\u001f\u007f\u2028\b\f\n\r\t\"\\\/\ud800x\udc00\ud83c\udfa1""#)
                .as_deref(),
            Some("\"\\u0000\\u001f\u{7f}\u{2028}\\b\\f\\n\\r\\t\\\"\\\\/\\ud800x\\udc00🎡\"")
        );
        assert_eq!(
            roundtrip(" { \"a\" : [ true , false , null , { } , [ ] ] } ").as_deref(),
            Some(r#"{"a":[true,false,null,{},[]]}"#)
        );
    }

    #[test]
    fn deep_nesting_parses_prints_and_drops_without_recursion() {
        let depth = 131_000;
        let src = format!("{}{}", "[".repeat(depth), "]".repeat(depth));
        let v = parse(&src).expect("deep array parses");
        assert_eq!(stringify(&v), src);
        drop(v);
        let src = format!("{}1{}", "{\"a\":".repeat(depth), "}".repeat(depth));
        assert_eq!(roundtrip(&src), Some(src));
        assert!(parse(&format!("{}{}", "[".repeat(depth), "]".repeat(depth - 1))).is_none());
    }

    #[test]
    fn number_to_string_follows_ecmascript() {
        let cases: &[(f64, &str)] = &[
            (0.0, "0"),
            (-0.0, "0"),
            (1.0, "1"),
            (-1.5, "-1.5"),
            (0.1, "0.1"),
            (1e21, "1e+21"),
            (1e20, "100000000000000000000"),
            (123e20, "1.23e+22"),
            (1e-6, "0.000001"),
            (1e-7, "1e-7"),
            (1.5e-7, "1.5e-7"),
            (5e-324, "5e-324"),
            (1.7976931348623157e308, "1.7976931348623157e+308"),
            (0.1 + 0.2, "0.30000000000000004"),
            (1800000000000.0, "1800000000000"),
            (f64::NAN, "NaN"),
            (f64::INFINITY, "Infinity"),
            (f64::NEG_INFINITY, "-Infinity"),
            (123.456, "123.456"),
            // Exact ties between two shortest outputs go to the even digit.
            (754029805213213.0 / 8.0, "94253725651651.62"),
            (64354490594277.0 / 32.0, "2011077831071.1562"),
            (39405387734987.0 / 32.0, "1231418366718.3438"),
        ];
        for &(x, want) in cases {
            assert_eq!(number_to_string(x), want, "{x:e}");
        }
    }

    #[test]
    fn string_to_number_follows_ecmascript() {
        let cases: &[(&str, f64)] = &[
            ("", 0.0),
            ("   ", 0.0),
            ("12", 12.0),
            (" 12 ", 12.0),
            ("\u{a0}12\u{feff}", 12.0),
            ("+5", 5.0),
            ("-5", -5.0),
            (".5", 0.5),
            ("5.", 5.0),
            ("1e3", 1000.0),
            ("1E-3", 0.001),
            ("0x1F", 31.0),
            ("0X1f", 31.0),
            ("0b101", 5.0),
            ("0o17", 15.0),
            ("Infinity", f64::INFINITY),
            ("+Infinity", f64::INFINITY),
            ("-Infinity", f64::NEG_INFINITY),
            ("1e1000", f64::INFINITY),
            ("0x20000000000001", 9007199254740992.0),
            ("0x20000000000003", 9007199254740996.0),
            ("0x20000000000002", 9007199254740994.0),
            ("0x200000000000011", 144115188075855904.0),
        ];
        for &(src, want) in cases {
            let got = string_to_number(&s(src));
            assert!(got == want, "{src:?} gave {got}, want {want}");
        }
        assert!(string_to_number(&s("-0")).is_sign_negative());
        let hex = format!("0x{}", "f".repeat(300));
        assert_eq!(string_to_number(&s(&hex)), f64::INFINITY);
        for nan in [
            "-0x10", "+0x10", "0x", "0b2", "1_000", "infinity", "inf", "nan", "NaN", "1e", "e5",
            ".", "+", "1 2", "\u{85}1", "0x1g", "1.5.5", "12px", "--1", "+-1",
        ] {
            assert!(string_to_number(&s(nan)).is_nan(), "{nan:?} should be NaN");
        }
        assert!(string_to_number(&units(&[0xd800])).is_nan());
    }

    #[test]
    fn to_string_and_to_number_follow_ecmascript() {
        let v = |src: &str| parse(src).unwrap();
        let str_of = |src: &str| to_string(&v(src)).map(|x| String::from_utf16_lossy(&x.0));
        assert_eq!(
            str_of(r#"[[1,[2,null]],{},true,"x",[]]"#).as_deref(),
            Ok("1,2,,[object Object],true,x,")
        );
        assert_eq!(str_of("null").as_deref(), Ok("null"));
        assert_eq!(str_of("1e21").as_deref(), Ok("1e+21"));
        assert_eq!(str_of(r#"{"a":1}"#).as_deref(), Ok("[object Object]"));
        assert_eq!(str_of(r#"{"toString":"x"}"#), Err(Throw::NoPrimitive));
        assert_eq!(str_of(r#"[1,{"toString":1}]"#), Err(Throw::NoPrimitive));
        assert_eq!(str_of(r#"{"valueOf":1}"#).as_deref(), Ok("[object Object]"));
        let deep = |n: usize| format!("{}{}", "[".repeat(n), "]".repeat(n));
        assert_eq!(str_of(&deep(JOIN_DEPTH_LIMIT)).as_deref(), Ok(""));
        assert_eq!(
            str_of(&deep(JOIN_DEPTH_LIMIT + 1)),
            Err(Throw::StackOverflow)
        );
        assert!(to_number(Some(&v(&deep(JOIN_DEPTH_LIMIT)))).unwrap() == 0.0);
        assert_eq!(
            to_number(Some(&v(&deep(JOIN_DEPTH_LIMIT + 1)))),
            Err(Throw::StackOverflow)
        );

        let num_of = |src: &str| to_number(Some(&v(src)));
        assert!(to_number(None).unwrap().is_nan());
        assert_eq!(num_of("null"), Ok(0.0));
        assert_eq!(num_of("true"), Ok(1.0));
        assert_eq!(num_of("false"), Ok(0.0));
        assert_eq!(num_of("\" 0x10 \""), Ok(16.0));
        assert_eq!(num_of("[\"5\"]"), Ok(5.0));
        assert_eq!(num_of("[[7]]"), Ok(7.0));
        assert_eq!(num_of("[]"), Ok(0.0));
        assert!(num_of("[1,2]").unwrap().is_nan());
        assert!(num_of("{}").unwrap().is_nan());
        assert_eq!(num_of(r#"{"toString":1}"#), Err(Throw::NoPrimitive));
        assert_eq!(num_of(r#"{"valueOf":2}"#).map(f64::is_nan), Ok(true));
    }

    #[test]
    fn math_round_follows_ecmascript() {
        let cases: &[(f64, f64)] = &[
            (2.5, 3.0),
            (-2.5, -2.0),
            (0.49999999999999994, 0.0),
            (-0.4, -0.0),
            (1.4, 1.0),
            (4503599627370495.5, 4503599627370496.0),
            (1e300, 1e300),
            (-7.5, -7.0),
        ];
        for &(x, want) in cases {
            let got = math_round(x);
            assert!(
                got == want && got.is_sign_negative() == want.is_sign_negative(),
                "round({x}) = {got}, want {want}"
            );
        }
        assert!(math_round(-0.5).is_sign_negative());
        assert!(math_round(-0.0).is_sign_negative());
        assert!(math_round(0.3).is_sign_positive());
    }

    #[test]
    fn obj_lookup_and_order() {
        let Some(Json::Obj(mut o)) = parse(r#"{"b":1,"a":"x","3":null}"#) else {
            panic!()
        };
        assert_eq!(o.get("a"), Some(&Json::Str(s("x"))));
        assert_eq!(o.get("z"), None);
        assert_eq!(
            o.ordered()
                .iter()
                .map(|(k, _)| String::from_utf16_lossy(&k.0))
                .collect::<Vec<_>>(),
            ["3", "b", "a"]
        );
        assert_eq!(o.take("b"), Some(Json::Num(1.0)));
        assert_eq!(o.take("missing"), None);
    }

    /// `[` × `n` around `inner`, closed again.
    fn nest(n: usize, inner: &str) -> Json {
        parse(&format!("{}{inner}{}", "[".repeat(n), "]".repeat(n))).unwrap()
    }

    #[test]
    fn an_object_deep_in_an_array_runs_out_of_stack_sooner() {
        // workerd: String() converts an object inside 4039 arrays, Number() inside 4038.
        let string = |n| to_string(&nest(n, "{}")).map(|x| x.len());
        assert_eq!(string(4039), Ok(15));
        assert_eq!(string(4040), Err(Throw::StackOverflow));
        let number = |n| to_number(Some(&nest(n, "{}"))).map(f64::is_nan);
        assert_eq!(number(4038), Ok(true));
        assert_eq!(number(4039), Err(Throw::StackOverflow));
        // Primitives cost nothing: 4040 arrays around one are fine.
        for leaf in ["1", "true", "null", "\"x\""] {
            assert!(to_string(&nest(JOIN_DEPTH_LIMIT, leaf)).is_ok(), "{leaf}");
            assert!(
                to_number(Some(&nest(JOIN_DEPTH_LIMIT, leaf))).is_ok(),
                "{leaf}"
            );
        }
    }

    #[test]
    fn stringify_leaves_the_fast_path_as_v8_does() {
        let recursive = |src: &str| stringify_is_recursive(&parse(src).unwrap());
        let members = |n: usize, repeats: usize| {
            let keys = (0..n).map(|i| format!("\"k{i}\":{i}"));
            let again = (0..repeats).map(|i| format!("\"k{}\":\"d\"", i % n));
            format!("{{{}}}", keys.chain(again).collect::<Vec<_>>().join(","))
        };
        for fast in [
            r#"{"a":1,"b":[1,{}]}"#,
            r#"{"4294967295":1}"#,
            r#"{"-1":1,"01":2,"1e3":3,"+1":4," 1":5}"#,
            r#"{"tojson":1,"TOJSON":2,"__proto__":3}"#,
            r#"{"a":1,"a":"x"}"#,
            r#"[[],{},"x",1.5,null,true]"#,
        ] {
            assert!(!recursive(fast), "{fast}");
        }
        assert!(!recursive(&members(127, 0)));
        assert!(!recursive(&members(100, 27)));
        for slow in [
            r#"{"0":1}"#,
            r#"{"4294967294":1}"#,
            r#"[1,[{"a":{"toJSON":1}}]]"#,
            r#"{"a":1,"0":1,"0":2}"#,
        ] {
            assert!(recursive(slow), "{slow}");
        }
        assert!(recursive(&members(128, 0)));
        assert!(recursive(&members(100, 28)));
        assert!(recursive(&members(1, 127)));
    }

    #[test]
    fn stringify_runs_out_of_stack_only_on_the_recursive_path() {
        let checked = |src: String| stringify_checked(&parse(&src).unwrap()).map(|s| s.len());
        // workerd: 5024 non-empty containers on one path were stored, 5025 were not.
        // A path of `n` non-empty containers in the given mix, below an array that has a trigger.
        let path = |mix: &str, n: usize| {
            let (mut open, mut close) = (String::new(), String::new());
            for c in mix.chars().cycle().take(n - 1) {
                open.push_str(if c == 'a' { "[" } else { "{\"a\":" });
                close.insert(0, if c == 'a' { ']' } else { '}' });
            }
            format!("[{{\"0\":1}},{open}1{close}]")
        };
        for mix in ["a", "o", "ao", "aao", "ooa"] {
            assert!(checked(path(mix, 5024)).is_ok(), "{mix}");
            assert_eq!(checked(path(mix, 5025)), Err(Throw::StackOverflow), "{mix}");
        }
        // Empty containers take no stack: `[]` and `{}` at depth 5025 are fine.
        let arrays = |n: usize, leaf: &str| {
            format!("[{{\"0\":1}},{}{leaf}{}]", "[".repeat(n), "]".repeat(n))
        };
        assert!(checked(arrays(5023, "[]")).is_ok());
        assert!(checked(arrays(5023, "{}")).is_ok());
        assert_eq!(checked(arrays(5023, "[1]")), Err(Throw::StackOverflow));
        // Without a trigger the fast path takes any depth a 256 KiB body can hold.
        let plain = format!("{}{}", "[".repeat(100_000), "]".repeat(100_000));
        assert_eq!(checked(plain), Ok(200_000));
    }

    #[test]
    fn iso_day_is_to_iso_string_sliced() {
        // node: new Date(t).toISOString().slice(0, 10)
        for (t, day) in [
            (1.8e12, "2027-01-15"),
            (1800000000123.0, "2027-01-15"),
            (0.0, "1970-01-01"),
            (1.5, "1970-01-01"),
            (-1.0, "1969-12-31"),
            (951782400000.0, "2000-02-29"),
            (8.64e15, "+275760-09"),
            (-8.64e15, "-271821-04"),
            (253402300800000.0, "+010000-01"),
            (-62198755200000.0, "-000001-01"),
        ] {
            assert_eq!(iso_day(t).as_deref(), Ok(day), "{t}");
        }
        for bad in [8.64e15 + 1.0, -8.64e15 - 1.0, 1e21, f64::NAN, f64::INFINITY] {
            assert_eq!(iso_day(bad), Err(Throw::InvalidTime), "{bad}");
        }
    }
}
