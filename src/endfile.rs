//! The compiled ending tables (`.out` files).
//!
//! A header of two little-endian 32-bit numbers, a version and the width of
//! the text field, is followed by records of fixed size.

use crate::form::{Flags, Form, Piece, FLAG_BYTES, MAX_DOMAINS};
use std::io;

const VERSION: u32 = 44440001;
const INFO_SIZE: usize = 4 + 2 + 4 + 4 + 4 + FLAG_BYTES + MAX_DOMAINS + 1;

pub fn encode(endings: &[Piece], width: usize) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend(VERSION.to_le_bytes());
    out.extend((width as u32).to_le_bytes());
    for e in endings {
        let end = out.len() + width;
        out.extend_from_slice(&e.text[..e.text.len().min(width)]);
        out.resize(end, 0);
        out.extend(e.form.to_bits().to_le_bytes());
        out.extend(e.dialect.to_le_bytes());
        out.extend(e.region.to_le_bytes());
        out.extend(e.stemtype.to_le_bytes());
        out.extend(e.derivtype.to_le_bytes());
        out.extend(e.flags.to_bytes());
        out.extend(e.domains);
    }
    out
}

pub fn decode(data: &[u8]) -> io::Result<Vec<Piece>> {
    let bad = |why: &str| io::Error::new(io::ErrorKind::InvalidData, why.to_string());
    let u32_at = |d: &[u8], i: usize| u32::from_le_bytes([d[i], d[i + 1], d[i + 2], d[i + 3]]);
    if data.len() < 8 || u32_at(data, 0) != VERSION {
        return Err(bad("not an ending table of this version of Morpheus"));
    }
    let width = u32_at(data, 4) as usize;
    let size = width + INFO_SIZE;
    if (data.len() - 8) % size != 0 {
        return Err(bad("truncated ending table"));
    }
    let records = data[8..].chunks_exact(size).map(|r| {
        let (text, r) = r.split_at(width);
        let mut e = Piece::default();
        e.text = text.split(|&c| c == 0).next().unwrap_or_default().into();
        e.form = Form::from_bits(u32_at(r, 0));
        e.dialect = i16::from_le_bytes([r[4], r[5]]);
        e.region = u32_at(r, 6);
        e.stemtype = u32_at(r, 10);
        e.derivtype = u32_at(r, 14);
        e.flags = Flags::from_bytes(&r[18..]);
        e.domains.copy_from_slice(&r[18 + FLAG_BYTES..]);
        e
    });
    Ok(records.collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::consts::flag;
    use crate::form::*;

    #[test]
    fn round_trip() {
        let mut e = Piece {
            text: b"ousi".into(),
            ..Default::default()
        };
        e.form = Form {
            voice: ACTIVE,
            mood: INDICATIVE,
            tense: PRESENT,
            person: PERS3,
            number: PLURAL,
            ..Default::default()
        };
        e.dialect = -2;
        e.stemtype = 0o1000001;
        e.flags.add(flag::NU_MOVABLE);
        e.flags.add(flag::T_PREVB);
        e.add_domain(70);
        let data = encode(&[e, Piece::default()], 7);
        let back = decode(&data).unwrap();
        assert_eq!(back.len(), 2);
        assert_eq!(back[0].info, e.info);
        assert_eq!(back[0].text, e.text);
        assert!(decode(&data[..data.len() - 1]).is_err());
    }
}
