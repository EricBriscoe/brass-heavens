//! lz-string 1.5.0's `decompressFromBase64`, with a limit on the output.
//!
//! An export string is untrusted text, and LZ output can grow with the square of its input: each
//! code may repeat the previous one plus a character, so 8 KB of base64 can expand to ten million
//! characters and the 256 KB the playtest Worker accepts to gigabytes. The JavaScript library has no
//! limit; this one stops at `max_units` code units. Below the limit it gives what lz-string gives,
//! including its quirks on corrupt input (a first code of 3 leaves `w` undefined, which later joins
//! as the text "undefined" or throws).

/// Why there is no text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LzError {
    /// lz-string throws (a TypeError reading `charAt` of undefined).
    Throws,
    /// The output would pass the limit.
    TooLong,
}

const BASE64: &[u8; 65] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/=";

fn base_value(unit: u16) -> u32 {
    // `getBaseValue`: undefined (read as 0 by `&`) for anything outside the alphabet.
    BASE64
        .iter()
        .position(|&c| u16::from(c) == unit)
        .map_or(0, |i| i as u32)
}

const UNDEFINED: [u16; 9] = [117, 110, 100, 101, 102, 105, 110, 101, 100];

struct Bits<'a> {
    input: &'a [u16],
    val: u32,
    position: u32,
    index: usize,
}

impl Bits<'_> {
    fn next_value(&self, i: usize) -> u32 {
        self.input.get(i).map_or(0, |&u| base_value(u))
    }

    /// `numBits` bits, least significant first.
    fn read(&mut self, num_bits: u32) -> u32 {
        let mut bits = 0;
        for k in 0..num_bits {
            let resb = self.val & self.position;
            self.position >>= 1;
            if self.position == 0 {
                self.position = 32;
                self.val = self.next_value(self.index);
                self.index += 1;
            }
            if resb > 0 {
                bits |= 1 << k;
            }
        }
        bits
    }
}

/// `LZString.decompressFromBase64(input)`: `Ok(None)` where it returns null, `Ok(Some(units))`
/// where it returns a string (possibly empty).
pub fn decompress_from_base64(input: &str, max_units: usize) -> Result<Option<Vec<u16>>, LzError> {
    let input: Vec<u16> = input.encode_utf16().collect();
    if input.is_empty() {
        return Ok(None);
    }
    let length = input.len();
    let mut d = Bits {
        input: &input,
        val: 0,
        position: 32,
        index: 1,
    };
    d.val = d.next_value(0);
    // Entries 0..=2 are the numbers 0, 1, 2 in JavaScript; codes never look them up.
    let mut dictionary: Vec<Option<Vec<u16>>> = vec![None, None, None];
    let mut enlarge_in: u64 = 4;
    let mut num_bits: u32 = 3;
    let mut result: Vec<u16> = Vec::new();
    let c: Option<Vec<u16>> = match d.read(2) {
        0 => Some(vec![d.read(8) as u16]),
        1 => Some(vec![d.read(16) as u16]),
        2 => return Ok(Some(Vec::new())),
        _ => None, // no case for 3: c stays undefined
    };
    dictionary.push(c.clone());
    let mut w = c;
    if let Some(w) = &w {
        result.extend_from_slice(w);
    }
    loop {
        if d.index > length {
            return Ok(Some(Vec::new()));
        }
        let mut code = d.read(num_bits) as usize;
        match code {
            0 | 1 => {
                let ch = d.read(if code == 0 { 8 } else { 16 }) as u16;
                dictionary.push(Some(vec![ch]));
                code = dictionary.len() - 1;
                enlarge_in -= 1;
            }
            2 => return Ok(Some(result)),
            _ => {}
        }
        if enlarge_in == 0 {
            enlarge_in = 1 << num_bits;
            num_bits += 1;
        }
        if num_bits > 30 {
            // JavaScript's 32-bit `power` never reaches 2^31: lz-string would loop forever. Only a
            // dictionary of a billion entries gets here, far past any limit.
            return Err(LzError::TooLong);
        }
        let entry: Vec<u16> = match dictionary.get(code) {
            Some(Some(e)) => e.clone(),
            _ if code == dictionary.len() => match &w {
                Some(w) => {
                    let mut e = w.clone();
                    e.push(w[0]);
                    e
                }
                None => return Err(LzError::Throws),
            },
            _ => return Ok(None),
        };
        if result.len() + entry.len() > max_units {
            return Err(LzError::TooLong);
        }
        result.extend_from_slice(&entry);
        // Add w + entry[0] to the dictionary (an undefined w joins as "undefined").
        let mut next = w.unwrap_or_else(|| UNDEFINED.to_vec());
        next.push(entry[0]);
        dictionary.push(Some(next));
        enlarge_in -= 1;
        w = Some(entry);
        if enlarge_in == 0 {
            enlarge_in = 1 << num_bits;
            num_bits += 1;
        }
    }
}
