//! Packs a built stem library for the web.
//!
//! usage: pack LIBRARY greek|latin LEMMAS OUTPUT
//!
//! LEMMAS lists `lemma<tab>number of pack` for the lemmas that are not in the
//! last pack. Writes OUTPUT-1.bin, OUTPUT-2.bin... The first one starts with the
//! size of the endings and rules, 4 bytes, and those.

use morpheus::greek::Lang;
use morpheus::library::{write_file, Library};
use morpheus::pack::{decode_base, encode_base, encode_stems, Stems};
use morpheus::squeeze::unsqueeze;
use std::collections::HashMap;

fn main() -> std::io::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let lang = if args[2] == "latin" {
        Lang::Latin
    } else {
        Lang::Greek
    };
    let lib = Library::open(args[1].as_ref(), lang)?;
    let list = std::fs::read(&args[3])?;
    let mut tiers: HashMap<&[u8], usize> = HashMap::new();
    for line in list.split(|&c| c == b'\n') {
        if let Some(tab) = line.iter().position(|&c| c == b'\t') {
            tiers.insert(&line[..tab], (line[tab + 1] - b'0') as usize);
        }
    }
    let count = tiers.values().max().map_or(1, |m| m + 2);
    let base = encode_base(&lib);
    let packs = encode_stems(&lib, count, |l| tiers.get(l).copied().unwrap_or(count - 1))?;

    // All packs together have to give the same indices.
    let copy = decode_base(lang, unsqueeze(&base)?)?;
    for name in ["nendind", "vbendind"] {
        let name = format!("endtables/indices/{name}");
        let (a, b) = (copy.read(&name)?, lib.read(&name)?);
        let differ = a
            .split(|&c| c == b'\n')
            .zip(b.split(|&c| c == b'\n'))
            .find(|(a, b)| a != b);
        if let Some((a, b)) = differ {
            panic!(
                "{name}:\n{}\n{}",
                String::from_utf8_lossy(a),
                String::from_utf8_lossy(b)
            );
        }
    }
    let mut stems = Stems::default();
    for pack in &packs {
        stems.add(unsqueeze(pack)?)?;
    }
    for (index, name) in stems
        .index()
        .iter()
        .zip(["steminds/nomind", "steminds/vbind"])
    {
        let want = lib.read(name)?;
        let lines = |d: &[u8]| {
            d.split(|&c| c == b'\n')
                .map(<[u8]>::to_vec)
                .collect::<Vec<_>>()
        };
        let (a, b) = (lines(index), lines(&want));
        let differ = a.iter().zip(&b).filter(|(a, b)| a != b).count();
        eprintln!(
            "{name}: {} lines, {} expected, {differ} differ",
            a.len(),
            b.len()
        );
        if let Some((a, b)) = a.iter().zip(&b).find(|(a, b)| a != b) {
            eprintln!(
                "  {}\n  {}",
                String::from_utf8_lossy(a),
                String::from_utf8_lossy(b)
            );
        }
    }

    for (i, pack) in packs.iter().enumerate() {
        let mut data = Vec::new();
        if i == 0 {
            data.extend((base.len() as u32).to_le_bytes());
            data.extend(&base);
        }
        data.extend(pack);
        write_file(format!("{}-{}.bin", args[4], i + 1).as_ref(), &data)?;
    }
    Ok(())
}
