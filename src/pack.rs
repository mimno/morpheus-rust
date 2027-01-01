//! A compact form of a stem library, for use where it has to be downloaded.
//!
//! One file has the endings and rules, and any number of others have stems.
//! Similar data is kept together in streams that are compressed one by one, and
//! stems are spelled as changes to their lemma. The indices are made again when the files are loaded.

use crate::endfile::{self, INFO_SIZE};
use crate::endings::{ending_index, read_table, table_names, Group, Table};
use crate::form::Piece;
use crate::greek::{is_accent, is_quant, Lang, DIAERESIS};
use crate::index::group_lines;
use crate::library::Library;
use crate::squeeze::squeeze;
use crate::text::{keys, split_key, table_lines};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io;

/// Files that the analyzer reads and that are packed as they are.
const FILES: [&str; 5] = [
    "rule_files/stemtypes.table",
    "rule_files/derivtypes.table",
    "rule_files/domainlist.table",
    "rule_files/raw_preverbs.table",
    "derivs/indices/derivind",
];

// ---- streams ------------------------------------------------------------

#[derive(Default)]
struct Writer(Vec<u8>);

impl Writer {
    fn number(&mut self, mut n: usize) {
        while n >= 0x80 {
            self.0.push(n as u8 | 0x80);
            n >>= 7;
        }
        self.0.push(n as u8);
    }
    fn text(&mut self, s: &[u8]) {
        self.0.extend_from_slice(s);
        self.0.push(b'\n');
    }
}

fn join_streams<const N: usize>(streams: [Writer; N]) -> Vec<u8> {
    squeeze(&streams.map(|s| s.0))
}

/// Reads what [`Writer`] has written. Past the end everything is empty.
struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn byte(&mut self) -> u8 {
        let (first, rest) = self.0.split_first().unwrap_or((&0, b""));
        self.0 = rest;
        *first
    }
    fn number(&mut self) -> usize {
        let mut n = 0;
        for shift in (0..28).step_by(7) {
            let b = self.byte() as usize;
            n |= (b & 0x7f) << shift;
            if b < 0x80 {
                break;
            }
        }
        n
    }
    fn bytes(&mut self, n: usize) -> &'a [u8] {
        let (head, rest) = self.0.split_at(n.min(self.0.len()));
        self.0 = rest;
        head
    }
    fn text(&mut self) -> &'a [u8] {
        let n = self
            .0
            .iter()
            .position(|&c| c == b'\n')
            .unwrap_or(self.0.len());
        let s = self.bytes(n);
        self.byte();
        s
    }
}

fn check_streams<const N: usize>(streams: Vec<Vec<u8>>) -> io::Result<[Vec<u8>; N]> {
    let bad = |_| io::Error::new(io::ErrorKind::InvalidData, "damaged stem library");
    streams.try_into().map_err(bad)
}

// ---- endings and rules --------------------------------------------------

/// Pack all of `lib` but its stems.
pub fn encode_base(lib: &Library) -> Vec<u8> {
    let mut files = Writer::default();
    for name in FILES {
        let data = lib.read(name).unwrap_or_default();
        let data = if name.ends_with(".table") {
            table_lines(&data).collect::<Vec<_>>().concat()
        } else {
            data
        };
        files.number(data.len());
        files.0.extend(data);
    }

    let mut ids: HashMap<Vec<u8>, usize> = HashMap::new();
    let (mut sizes, mut texts) = (Writer::default(), Writer::default());
    let (mut low, mut high) = (Writer::default(), Writer::default());
    let mut infos = Vec::new();
    for group in [Group::Nominal, Group::Verbal] {
        for name in table_names(lib, group) {
            let table = read_table(lib, Table::Inflection, &name);
            sizes.number(table.len());
            for e in &table {
                let mut info = e.info;
                // Almost always 0, but one table has the wrong stem type.
                info.stemtype ^= lib.keys.value(name.as_bytes());
                let record = endfile::encode_info(&info);
                let next = ids.len();
                let id = *ids.entry(record.clone()).or_insert(next);
                if id == next {
                    infos.push(record);
                }
                texts.text(&e.text);
                low.0.push(id as u8);
                high.0.push((id >> 8) as u8);
            }
        }
    }
    let mut columns = Writer::default();
    // Most columns are empty.
    columns.number(infos.len());
    for i in 0..INFO_SIZE {
        let used = infos.iter().any(|r| r[i] != 0);
        columns.0.push(used as u8);
        if used {
            columns.0.extend(infos.iter().map(|r| r[i]));
        }
    }
    join_streams([files, sizes, texts, low, high, columns])
}

/// A library without stems, from the unsqueezed streams.
pub fn decode_base(lang: Lang, streams: Vec<Vec<u8>>) -> io::Result<Library> {
    let streams: [_; 6] = check_streams(streams)?;
    let [mut files, mut sizes, mut texts, mut low, mut high, mut columns] =
        streams.each_ref().map(|s| Reader(s));
    let named = FILES.iter().map(|name| {
        let n = files.number();
        (name.to_string(), files.bytes(n).to_vec())
    });
    let mut lib = Library::in_memory(lang, named.collect())?;

    let count = columns.number();
    let columns: [&[u8]; INFO_SIZE] = std::array::from_fn(|_| match columns.byte() {
        0 => &b""[..],
        _ => columns.bytes(count),
    });
    let info = |id: usize| endfile::decode_info(&columns.map(|c| c.get(id).copied().unwrap_or(0)));
    let infos: Vec<_> = (0..count).map(info).collect();
    let mut indices = Vec::new();
    for group in [Group::Nominal, Group::Verbal] {
        let mut tables = Vec::new();
        for name in table_names(&lib, group) {
            let stemtype = lib.keys.value(name.as_bytes());
            let mut table = Vec::new();
            for _ in 0..sizes.number() {
                let id = low.byte() as usize | (high.byte() as usize) << 8;
                let mut info = infos.get(id).copied().unwrap_or_default();
                info.stemtype ^= stemtype;
                table.push(Piece {
                    info,
                    text: texts.text().into(),
                });
            }
            // Some types have several names, and go by the first.
            if lib.keys.stemtype_name(stemtype) == name.as_bytes() {
                lib.set_endings(stemtype, table.clone());
            }
            tables.push(table);
        }
        indices.push((group, ending_index(&lib.keys, tables.into_iter())));
    }
    for (group, index) in indices {
        lib.add_file(group.index(), index);
    }
    Ok(lib)
}

// ---- stems --------------------------------------------------------------

fn is_mark(c: u8) -> bool {
    is_accent(c) || is_quant(c) || c == DIAERESIS
}

fn plain(s: &[u8]) -> Vec<u8> {
    s.iter().copied().filter(|&c| !is_mark(c)).collect()
}

fn shared(a: &[u8], b: &[u8]) -> usize {
    a.iter().zip(b).take_while(|(a, b)| a == b).count()
}

/// A line of an index: what kind of stem it has, the stem, and an entry
/// `spelling:lemma:description` for it.
struct Entry {
    kind: u8,
    stem: Vec<u8>,
    spelling: Vec<u8>,
    description: Vec<u8>,
}

/// The index entries of `lib`, by lemma.
fn read_entries(lib: &Library) -> io::Result<BTreeMap<Vec<u8>, Vec<Entry>>> {
    let mut all: BTreeMap<Vec<u8>, Vec<Entry>> = BTreeMap::new();
    for (verbal, name) in ["steminds/nomind", "steminds/vbind"]
        .into_iter()
        .enumerate()
    {
        for line in lib.read(name)?.split(|&c| c == b'\n') {
            let (key, entries) = split_key(line).unwrap_or_default();
            let digit = key
                .first()
                .filter(|c| c.is_ascii_digit())
                .map_or(0, |c| c - b'0');
            for entry in keys(entries) {
                let mut parts = entry.splitn(3, |&c| c == b':');
                let mut next = || parts.next().unwrap_or_default().to_vec();
                let (spelling, lemma, description) = (next(), next(), next());
                let kind = digit << 1 | verbal as u8;
                let stem = key[(digit > 0) as usize..].to_vec();
                all.entry(lemma).or_default().push(Entry {
                    kind,
                    stem,
                    spelling,
                    description,
                });
            }
        }
    }
    Ok(all)
}

/// The listed compound verbs, each with the lemma that the analyzer finds.
fn read_compounds(lib: &Library) -> Vec<(Vec<u8>, Vec<u8>)> {
    let lines = lib.read("stemsrc/vbs.cmp.ml").unwrap_or_default();
    let mut keys: Vec<_> = lines
        .split(|&c| c == b'\n')
        .filter_map(split_key)
        .map(|(key, _)| key.to_vec())
        .collect();
    keys.sort();
    keys.dedup();
    let find = |k: Vec<u8>| Some((lib.compound_verb(&k)?.to_vec(), k)).map(|(l, k)| (k, l));
    keys.into_iter()
        .filter_map(find)
        .filter(|(_, l)| !l.is_empty())
        .collect()
}

/// Divide the stems of `lib` into packs. `pack_of` gives the number of the
/// pack for a lemma, or for a compound verb such as `@a)na/-lu/w`.
pub fn encode_stems(
    lib: &Library,
    packs: usize,
    pack_of: impl Fn(&[u8]) -> usize,
) -> io::Result<Vec<Vec<u8>>> {
    let mut parts: Vec<Vec<_>> = (0..packs).map(|_| Vec::new()).collect();
    for item in read_entries(lib)? {
        parts[pack_of(&item.0).min(packs - 1)].push(item);
    }
    let mut compounds: Vec<Writer> = (0..packs).map(|_| Writer::default()).collect();
    for (key, lemma) in read_compounds(lib) {
        let pack = pack_of(&[b"@", &key[..]].concat()).min(packs - 1);
        compounds[pack].text(&[&key, &b" "[..], &lemma].concat());
    }
    Ok(parts
        .iter()
        .zip(compounds)
        .map(|(p, c)| encode_part(p, c))
        .collect())
}

fn encode_part(lemmas: &[(Vec<u8>, Vec<Entry>)], compounds: Writer) -> Vec<u8> {
    let mut uses: HashMap<&[u8], usize> = HashMap::new();
    for e in lemmas.iter().flat_map(|(_, entries)| entries) {
        *uses.entry(&e.description).or_default() += 1;
    }
    let mut descriptions: Vec<_> = uses.into_iter().collect();
    descriptions.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    let ids: HashMap<_, _> = descriptions
        .iter()
        .enumerate()
        .map(|(i, d)| (d.0, i))
        .collect();

    let mut streams: [Writer; 11] = Default::default();
    streams[10] = compounds;
    let [names, overlap, tails, counts, kinds, cuts, stems, spellings, low, high, _] = &mut streams;
    for (d, _) in &descriptions {
        names.text(d);
    }
    let mut previous: &[u8] = b"";
    for (lemma, entries) in lemmas {
        let n = shared(previous, lemma);
        overlap.number(n);
        tails.text(&lemma[n..]);
        previous = lemma;
        counts.number(entries.len());
        let base = plain(lemma);
        for e in entries {
            kinds.0.push(e.kind);
            let n = shared(&base, &e.stem);
            cuts.number(base.len() - n);
            stems.text(&e.stem[n..]);
            // Diacritics, each after the number of letters to skip.
            if e.spelling != e.stem && plain(&e.spelling) == e.stem {
                let mut gap = b'a';
                for &c in &e.spelling {
                    if is_mark(c) {
                        spellings.0.extend([gap, c]);
                        gap = b'a';
                    } else {
                        gap += 1;
                    }
                }
            } else if !e.spelling.is_empty() {
                spellings.0.push(b'!');
                spellings.0.extend_from_slice(&e.spelling);
            }
            spellings.text(b"");
            let id = ids[&e.description[..]];
            low.0.push(id as u8);
            high.0.push((id >> 8) as u8);
        }
    }
    join_streams(streams)
}

fn add_marks(stem: &[u8], marks: &[u8]) -> Vec<u8> {
    if let Some(s) = marks.strip_prefix(b"!") {
        return s.to_vec();
    }
    let mut out = Vec::new();
    if marks.is_empty() {
        return out;
    }
    let mut rest = Reader(stem);
    for pair in marks.chunks_exact(2) {
        out.extend_from_slice(rest.bytes(pair[0].wrapping_sub(b'a') as usize));
        out.push(pair[1]);
    }
    out.extend_from_slice(rest.0);
    out
}

/// Stems that have been loaded from packs. More can be added to them.
#[derive(Default)]
pub struct Stems {
    /// Nominal and verbal index lines.
    entries: [Vec<Vec<u8>>; 2],
    lemmas: HashSet<Vec<u8>>,
    compounds: Vec<Vec<u8>>,
}

impl Stems {
    /// Add a pack, given its unsqueezed streams.
    pub fn add(&mut self, streams: Vec<Vec<u8>>) -> io::Result<()> {
        let streams: [_; 11] = check_streams(streams)?;
        let [mut names, mut overlap, mut tails, mut counts, mut kinds, mut cuts, mut stems, mut spellings, mut low, mut high, compounds] =
            streams.each_ref().map(|s| Reader(s));
        let listed = compounds.0.split(|&c| c == b'\n').filter(|l| !l.is_empty());
        self.compounds.extend(listed.map(<[u8]>::to_vec));
        let mut descriptions = Vec::new();
        while !names.0.is_empty() {
            descriptions.push(names.text());
        }
        let mut lemma = Vec::new();
        while !overlap.0.is_empty() {
            lemma.truncate(overlap.number());
            lemma.extend_from_slice(tails.text());
            let count = counts.number();
            if !self.lemmas.insert(lemma.clone()) {
                return Err(io::Error::new(
                    io::ErrorKind::AlreadyExists,
                    "stems loaded twice",
                ));
            }
            let base = plain(&lemma);
            for _ in 0..count {
                let kind = kinds.byte();
                let n = base.len().saturating_sub(cuts.number());
                let stem = [&base[..n], stems.text()].concat();
                let spelling = add_marks(&stem, spellings.text());
                let id = low.byte() as usize | (high.byte() as usize) << 8;
                let description = descriptions.get(id).copied().unwrap_or_default();
                let digit = [b'0' + (kind >> 1)];
                let digit = if kind > 1 { &digit[..] } else { b"" };
                let colon = if description.is_empty() {
                    &b""[..]
                } else {
                    b":"
                };
                let parts = [
                    digit,
                    &stem,
                    b" ",
                    &spelling,
                    b":",
                    &lemma,
                    colon,
                    description,
                ];
                self.entries[(kind & 1) as usize].push(parts.concat());
            }
        }
        Ok(())
    }

    /// Use these stems in `lib`.
    pub fn install(&self, lib: &mut Library) {
        let [nouns, verbs] = self.index();
        lib.set_stems(nouns, verbs);
        let mut compounds = self.compounds.clone();
        compounds.sort();
        lib.set_compounds(compounds.join(&b'\n'));
    }

    pub fn lemma_count(&self) -> usize {
        self.lemmas.len()
    }

    /// The nominal and the verbal index.
    pub fn index(&self) -> [Vec<u8>; 2] {
        self.entries.clone().map(|e| group_lines(e, false))
    }
}
