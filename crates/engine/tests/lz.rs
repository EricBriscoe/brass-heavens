//! The engine's lz-string decompressor against lz-string 1.5.0 (fixtures recorded with a
//! TypeScript script, `scripts/fixtures/lz.ts` at 5f169ed, not kept:
//! real export bodies, truncated and corrupted ones, and garbage), and its output limit.

use brass_engine::lz::{LzError, decompress_from_base64};
use brass_engine::save::{MAX_SAVE_UNITS, import_string};
use serde_json::Value;
use std::time::Instant;

/// "length:hash" of the code units, as the fixture script writes it (64-bit FNV-1a over the low
/// then high byte of each unit).
fn digest(units: &[u16]) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &u in units {
        for b in [u & 0xff, u >> 8] {
            h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
        }
    }
    format!("{}:{h:016x}", units.len())
}

#[test]
fn decompresses_as_lz_string_does() {
    let fx: Value = serde_json::from_str(include_str!("fixtures/lz.json")).unwrap();
    let cases = fx["cases"].as_array().unwrap();
    assert!(cases.len() > 1500);
    let mut bad = Vec::new();
    for c in cases {
        let input = c[0].as_str().unwrap();
        let got = decompress_from_base64(input, MAX_SAVE_UNITS);
        let ok = match &c[1] {
            Value::Null => got == Ok(None),
            Value::String(d) => matches!(&got, Ok(Some(u)) if digest(u) == *d),
            Value::Object(_) => got == Err(LzError::Throws),
            other => panic!("{other}"),
        };
        if !ok {
            bad.push(format!(
                "{input:?}: {:?} vs {}",
                got.map(|o| o.map(|u| digest(&u))),
                c[1]
            ));
        }
    }
    assert!(
        bad.is_empty(),
        "{} of {} differ: {:?}",
        bad.len(),
        cases.len(),
        &bad[..bad.len().min(5)]
    );
}

/// A body whose every code repeats the previous output plus its first character: k codes expand
/// to about k²/2 characters.
fn bomb(codes: usize) -> String {
    let mut bits: Vec<bool> = Vec::new();
    let mut put = |v: u64, n: u32| (0..n).for_each(|k| bits.push(v >> k & 1 == 1));
    put(0, 2); // a literal 8-bit character...
    put(u64::from(b'a'), 8); // ...'a'
    let (mut dict_size, mut num_bits, mut enlarge_in) = (4u64, 3u32, 4u64);
    for _ in 0..codes {
        put(dict_size, num_bits); // the entry not yet in the dictionary: w + w[0]
        dict_size += 1;
        enlarge_in -= 1;
        if enlarge_in == 0 {
            enlarge_in = 1 << num_bits;
            num_bits += 1;
        }
    }
    put(2, num_bits); // end of stream
    const B64: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out: String = bits
        .chunks(6)
        .map(|c| {
            let v = c
                .iter()
                .enumerate()
                .fold(0, |v, (i, &b)| v | (usize::from(b) << (5 - i)));
            B64[v] as char
        })
        .collect();
    out.push('A');
    out
}

#[test]
fn a_small_body_that_expands_without_end_is_refused_quickly() {
    // Sanity: the construction is what lz-string decodes (sum of 1..=k+1 characters of 'a').
    let small = decompress_from_base64(&bomb(100), usize::MAX)
        .unwrap()
        .unwrap();
    assert_eq!(small.len(), 101 * 102 / 2);
    assert!(small.iter().all(|&u| u == u16::from(b'a')));
    // About 20,000 codes, 60 KB of text: lz-string would build 200 million characters.
    let body = bomb(20_000);
    assert!(body.len() < 64 * 1024, "{}", body.len());
    let t = Instant::now();
    assert_eq!(
        decompress_from_base64(&body, MAX_SAVE_UNITS),
        Err(LzError::TooLong)
    );
    assert_eq!(
        import_string(&format!("BH1:{body}")).unwrap_err().0,
        "That save string is damaged."
    );
    assert!(t.elapsed().as_secs() < 10, "{:?}", t.elapsed());
}
