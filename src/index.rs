//! Sorted text files that map a stem or ending to what is known about it.

use crate::form::{search, search_near};
use crate::greek::{compare, compare_prefix, strip_quantity};
use crate::sort::qsort;
use crate::text::*;

/// A file of lines `key description`, sorted by key and searched by bisection.
pub struct LineIndex {
    data: Vec<u8>,
    lines: Vec<(u32, u32)>,
}

impl LineIndex {
    pub fn new(data: Vec<u8>) -> LineIndex {
        let mut start = 0;
        let lines = if data.is_empty() {
            Vec::new()
        } else {
            data.split(|&c| c == b'\n')
                .map(|l| {
                    let range = (start as u32, (start + l.len()) as u32);
                    start += l.len() + 1;
                    range
                })
                .collect()
        };
        LineIndex { data, lines }
    }

    /// The description of `key`.
    pub fn find(&self, key: &[u8], cmp: fn(&[u8], &[u8]) -> i32) -> Option<&[u8]> {
        let mut tag = Word::from(key);
        tag.cat_word(b" ");
        let line = |&(a, b): &(u32, u32)| &self.data[a as usize..b as usize];
        let hit = search(&self.lines, |l| {
            let l = line(l);
            cmp(&tag, &l[..l.len().min(tag.len())])
        });
        hit.ok().map(|i| &line(&self.lines[i])[tag.len()..])
    }
}

const KEY: usize = 8;
/// A key is recorded at least this many lines after the one before.
const SPACING: u32 = 10;
/// Length of a line buffer in the original program.
const LINE: usize = 4096;

/// A sorted file of `key:type:description` lines too large to split into
/// lines up front, with a sparse index of keys and offsets.
pub struct StemIndex {
    data: Vec<u8>,
    tags: Vec<([u8; KEY], u32)>,
}

impl StemIndex {
    pub fn new(data: Vec<u8>, sparse: &[u8]) -> StemIndex {
        let mut index = StemIndex::with_tags(data, sparse);
        // The original counts records as if they were 16 bytes long. Keys past
        // that point are found from the last one it keeps.
        index.tags.truncate(sparse.len() / 16);
        index
    }

    /// Make the sparse index as well.
    pub fn build(data: Vec<u8>) -> StemIndex {
        let sparse = sparse_index(&data);
        StemIndex::with_tags(data, &sparse)
    }

    fn with_tags(data: Vec<u8>, sparse: &[u8]) -> StemIndex {
        let tags = sparse
            .chunks_exact(KEY + 4)
            .map(|r| {
                let mut key = [0; KEY];
                key.copy_from_slice(&r[..KEY]);
                (key, u32::from_le_bytes([r[8], r[9], r[10], r[11]]))
            })
            .collect();
        StemIndex { data, tags }
    }

    pub fn find(&self, key: &[u8]) -> Option<&[u8]> {
        let tag = &key[..key.len().min(KEY)];
        let text = |k: &[u8; KEY]| k.iter().position(|&c| c == 0).unwrap_or(KEY);
        let i = search_near(&self.tags, |(k, _)| compare(tag, &k[..text(k)]));
        let start = if i == 0 { 0 } else { self.tags[i].1 as usize };
        for (_, line) in lines(&self.data[start.min(self.data.len())..], LINE) {
            match compare_prefix(key, line, key.len()) {
                0 if is_space(line.at(key.len())) => return Some(skip_space(&line[key.len()..])),
                c if c < 0 => return None,
                _ => {}
            }
        }
        None
    }
}

/// Build the sparse index that [`StemIndex`] reads.
pub fn sparse_index(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut key = [0u8; KEY + 1];
    let mut previous = Word::new();
    let mut since = SPACING + 1;
    for (offset, line) in lines(data, LINE) {
        if is_blank(line) || line[0] == b'#' {
            continue;
        }
        let n = line
            .iter()
            .skip(1)
            .take(KEY - 1)
            .take_while(|&&c| !is_space(c))
            .count()
            + 1;
        // Bytes after a short key are left over from longer ones before it.
        key[..n].copy_from_slice(&line[..n]);
        key[n] = 0;
        since += 1;
        if since >= SPACING && compare(&key[..n], &previous) != 0 {
            out.extend_from_slice(&key[..KEY]);
            out.extend((offset as u32).to_le_bytes());
            since = 0;
        }
        previous = key[..n].into();
    }
    out
}

/// Group `key<tab>description` lines by key: each output line has the key and
/// then the different descriptions, in order.
pub fn group_lines(mut entries: Vec<Vec<u8>>, final_newline: bool) -> Vec<u8> {
    qsort(&mut entries, &mut |a, b| compare(a, b));
    let mut out = Vec::new();
    let mut previous: (&[u8], &[u8]) = (b"", b"");
    for e in &entries {
        let (key, text) = split_key(e).unwrap_or_default();
        if compare(key, previous.0) != 0 {
            if !previous.0.is_empty() {
                out.push(b'\n');
            }
            out.extend_from_slice(key);
            out.push(b' ');
            out.extend_from_slice(text);
        } else if previous.1 != text {
            out.push(b' ');
            out.extend_from_slice(text);
        }
        previous = (key, text);
    }
    if final_newline {
        out.push(b'\n');
    }
    out
}

/// Spell an ending without diacritics, as indices do. `None` if nothing is
/// left of it.
pub fn bare_ending(s: &[u8]) -> Option<Word> {
    let mut w = Word::from(s);
    w.retain(|c| c != crate::greek::DIAERESIS && !crate::greek::is_accent(c));
    strip_quantity(&mut w);
    if w.at(0) != b'*' && w.from_end(1) == b'*' {
        w.pop();
    }
    (!w.is_empty()).then_some(w)
}
