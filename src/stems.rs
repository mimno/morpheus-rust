//! Building the stem indices `nomind` and `vbind` from files of stems.

use crate::consts::flag;
use crate::endings::takes_nu_movable;
use crate::form::*;
use crate::greek::*;
use crate::index::{group_lines, sparse_index};
use crate::keys::{Keys, Target};
use crate::library::{write_file, Library};
use crate::text::*;
use std::collections::HashMap;
use std::io;
use std::path::PathBuf;

const LINE: usize = 5120;

/// Everything that is the same for all spellings of a stem.
struct Entry<'a> {
    keys: &'a Keys,
    /// What kind of stem it is: `1` for an irregular verb form, `2` for an
    /// indeclinable word, `3` for a verb root, and nothing for other stems.
    prefix: &'a [u8],
    lemma: &'a [u8],
    avoid: Info,
    preverb: Word,
}

fn plain(w: &Word) -> Word {
    let mut w = *w;
    strip_quantity(&mut w);
    strip_accents(&mut w);
    strip_diaeresis(&mut w);
    w
}

impl Entry<'_> {
    /// Add a line for `stem`, whose full spelling is `marked` if that is
    /// different.
    fn add(&self, stem: &Word, marked: &Word, info: &Info, out: &mut Vec<Vec<u8>>) {
        let full = if marked.is_empty() { *stem } else { *marked };
        let word = Piece {
            info: *info,
            text: full,
        };
        if matches!(self.prefix, b"1" | b"2") && takes_nu_movable(&word) {
            let mut longer = word;
            longer.text.cat_word(b"n");
            longer.flags.add(flag::NU_MOVABLE);
            self.add(&plain(&longer.text), &longer.text, &longer.info, out);
        }
        let mut line = [self.prefix, stem, b" ", marked, b":", self.lemma].concat();
        line.extend(self.keys.describe(info, b":", false));
        if !self.preverb.is_empty() {
            let tag: &[u8] = if info.has(flag::ROOT_PREVERB) {
                b":rpb:"
            } else {
                b":pb:"
            };
            line.extend([tag, &self.preverb, b":"].concat());
        }
        let avoid = self.keys.describe(&self.avoid, b":", false);
        if !avoid.is_empty() {
            line.extend_from_slice(b":not");
            line.extend(avoid);
        }
        out.push(line);
    }

    /// Add the stem with an acute on the given syllable.
    fn add_accented(&self, full: &Word, syll: usize, info: &Info, out: &mut Vec<Vec<u8>>) -> bool {
        let Some(p) = syllable(full, syll) else {
            return false;
        };
        let mut marked = *full;
        add_accent(&mut marked, ACUTE, p);
        self.add(&plain(&marked), &marked, info, out);
        true
    }
}

/// Add the lines for a stem, and return it without diacritics.
fn index_stem(
    keys: &Keys,
    prefix: &[u8],
    stem: &[u8],
    lemma: &[u8],
    description: &[u8],
    out: &mut Vec<Vec<u8>>,
) -> Word {
    let mut description = description.to_vec();
    comma_to_space(&mut description);
    let mut word = GkWord::default();
    let (mut info, mut avoid) = (Info::default(), Info::default());
    keys.scan(
        &description,
        &mut word,
        Target::Separate(&mut info),
        Some(&mut avoid),
    );
    if word.preverb.has(flag::ROOT_PREVERB) {
        info.flags.add(flag::ROOT_PREVERB);
    }

    let mut full = Word::from(stem);
    strip_hyphens(&mut full);
    strip_short_marks(&mut full);
    let bare = plain(&full);
    let marked = if bare == full { Word::new() } else { full };
    let entry = Entry {
        keys,
        prefix,
        lemma,
        avoid,
        preverb: word.preverb.text,
    };
    entry.add(&bare, &marked, &info, out);
    if info.has(flag::PROCLITIC) && !entry.add_accented(&full, PENULT, &info, out) {
        entry.add_accented(&full, ULTIMA, &info, out);
    }
    bare
}

/// The first two words of a line, and the space between them.
fn base_entry(line: &[u8]) -> Vec<u8> {
    let (_, rest) = split_key(line).unwrap_or_default();
    let n = rest.iter().position(|&c| is_space(c)).unwrap_or(rest.len());
    line[..line.len() - rest.len() + n].to_vec()
}

/// Turn a file of stems into the lines of an index, in the order of the file.
fn index_entries(keys: &Keys, source: &[u8]) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    let mut lemma: &[u8] = b"";
    // `@` lines vary the description of the nominal stem above them.
    let mut base = Vec::new();
    // An entry without a stem repeats the one before it.
    let mut stem = Word::new();
    for (_, line) in lines(source, LINE) {
        if let Some(l) = line.strip_prefix(b":le:") {
            lemma = split_key(l).unwrap_or_default().0;
            base.clear();
            continue;
        }
        let varied;
        let line: &[u8] = if line[0] == b'@' {
            if base.is_empty() {
                continue;
            }
            varied = [&base, &b" "[..], &line[1..]].concat();
            &varied
        } else {
            line
        };
        if line.len() < 4 {
            continue;
        }
        let (tag, rest) = line.split_at(4);
        let prefix: &[u8] = match tag {
            b":aj:" | b":no:" | b":vs:" => b"",
            b":vb:" => b"1",
            b":wd:" => b"2",
            b":de:" => b"3",
            _ => continue,
        };
        if matches!(tag, b":aj:" | b":no:") {
            base = base_entry(line);
        }
        let (new_stem, description) = split_key(rest).unwrap_or((&stem, b""));
        stem = new_stem.into();
        if tag == b":de:" && find(b"pres_redupl", description).is_some() {
            continue;
        }
        stem = index_stem(keys, prefix, &stem, lemma, description, &mut out);
    }
    out
}

/// Index the stems in `source`, writing `steminds/<name>` and its sparse index.
pub fn index_stems(lib: &Library, source: &[u8], name: &str) -> io::Result<()> {
    let index = group_lines(index_entries(&lib.keys, source), false);
    write_file(
        &lib.path(&format!("steminds/{name}.lindex")),
        &sparse_index(&index),
    )?;
    write_file(&lib.path(&format!("steminds/{name}")), &index)
}

// ---- Greek proper names -------------------------------------------------

/// Find `word` in `s` with word boundaries on its left and, if `whole`, on its
/// right.
fn find_word(s: &[u8], word: &[u8], whole: bool) -> Option<usize> {
    let letter = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
    (0..s.len()).find(|&i| {
        s[i..].starts_with(word)
            && (i == 0 || !letter(s[i - 1]))
            && !(whole && letter(s.at(i + word.len())))
    })
}

fn replace(s: &[u8], at: Option<usize>, len: usize, new: &[u8]) -> Vec<u8> {
    match at {
        Some(i) => [&s[..i], new, &s[i + len..]].concat(),
        None => s.to_vec(),
    }
}

const NAME: &[u8] = b"pers_name";

/// Restrict the names of persons to the singular, and add entries for the
/// plural and dual of each that denote groups of people. `entities` lists
/// lemmas that are names and are not marked as such.
pub fn constrain_names(files: &[Vec<u8>], entities: &[u8]) -> Vec<u8> {
    let mut kinds: HashMap<&[u8], &[u8]> = HashMap::new();
    for line in entities.split(|&c| c == b'\n') {
        let mut fields = line.split(|&c| is_space(c)).filter(|f| !f.is_empty());
        if let Some(lemma) = fields.next() {
            kinds.insert(lemma, fields.next().unwrap_or_default());
        }
    }
    let mut out = Vec::new();
    let mut lemma: &[u8] = b"";
    for line in files
        .iter()
        .flat_map(|f| f.split_inclusive(|&c| c == b'\n'))
    {
        let (text, newline) = match line.split_last() {
            Some((b'\n', text)) => (text, &b"\n"[..]),
            _ => (line, &b""[..]),
        };
        if let Some(i) = find(b":le:", text).filter(|i| i + 4 < text.len()) {
            let end = text
                .iter()
                .rposition(|&c| !is_space(c))
                .map_or(0, |n| n + 1);
            lemma = &text[(i + 4).min(end)..end];
        }
        let mut text = text.to_vec();
        if text.starts_with(b":no:")
            && kinds
                .get(lemma)
                .is_some_and(|k| find(b"person", k).is_some())
            && find(NAME, &text).is_none()
        {
            text.extend([b" ", NAME].concat());
        }
        if let Some(mut i) = find(NAME, &text) {
            if find_word(&text, b"sg", false).is_none() {
                loop {
                    i += NAME.len();
                    text.splice(i..i, *b" sg");
                    match find(NAME, &text[i..]) {
                        Some(j) => i += j,
                        None => break,
                    }
                }
            }
        }
        out.extend([&text, newline].concat());

        let named =
            find(b":no", &text).filter(|i| find(NAME, &text[(i + 4).min(text.len())..]).is_some());
        if named.is_some() {
            let group = replace(&text, find(NAME, &text), NAME.len(), b"is_group");
            for (text, number) in [(&group, b"pl" as &[u8]), (&text, b"dual")] {
                let text = replace(text, find_word(text, b"sg", true), 2, number);
                out.extend(
                    [
                        b":le:", lemma, b"-pl\n", &text, newline, b"\n", lemma, b"\n",
                    ]
                    .concat(),
                );
            }
        }
    }
    out
}

/// The nominal stem files of a language, in the order they are indexed.
fn noun_files(lib: &Library) -> io::Result<Vec<PathBuf>> {
    let dir = lib.path("stemsrc");
    let mut names = Vec::new();
    for entry in std::fs::read_dir(&dir)? {
        names.push(entry?.file_name().to_string_lossy().into_owned());
    }
    names.sort();
    let pick = |f: &dyn Fn(&str) -> bool| -> Vec<PathBuf> {
        names
            .iter()
            .filter(|n| !n.ends_with('~') && f(n))
            .map(|n| dir.join(n))
            .collect()
    };
    let mut files = pick(&|n| n.starts_with("nom."));
    let last: &[&str] = match lib.lang {
        Lang::Greek => {
            files.extend(pick(&|n| {
                n.strip_prefix("nom")
                    .is_some_and(|n| n.as_bytes().at(0).is_ascii_digit())
            }));
            &["lsj.nom", "lsj.byhand"]
        }
        Lang::Latin => &["ls.nom"],
        Lang::Italian => &[],
    };
    files.extend(last.iter().map(|n| dir.join(n)));
    Ok(files)
}

/// All nominal stems, ready to be indexed.
pub fn noun_source(lib: &Library) -> io::Result<Vec<u8>> {
    let files = noun_files(lib)?;
    let texts = files
        .iter()
        .map(|f| crate::library::read_file(f))
        .collect::<io::Result<Vec<_>>>()?;
    if lib.lang.is_greek() {
        Ok(constrain_names(
            &texts,
            &lib.read("stemsrc/entitylist-byhand.txt")?,
        ))
    } else {
        Ok(texts.concat())
    }
}

/// All verbs, ready to be conjugated.
pub fn verb_source(lib: &Library) -> io::Result<Vec<u8>> {
    let names: &[&str] = match lib.lang {
        Lang::Greek => &["vbs.irreg", "vbs.simp.ml", "vbs.simp.02.new", "lsj.vbs"],
        Lang::Latin => &["vbs.latin.bas", "vbs.latin.irreg", "vbs.latin", "vbs.irreg"],
        Lang::Italian => &["vbs.basic", "vbs.italian", "vbs.irreg"],
    };
    let mut text = Vec::new();
    for name in names {
        text.extend(lib.read(&format!("stemsrc/{name}"))?);
    }
    if lib.lang == Lang::Latin {
        text = split_v_perfects(&text);
    }
    Ok(text)
}

/// Rewrite perfects like `ama_v perfstem` as `am avperf`, the stem type for
/// perfects in -vi, which can be syncopated.
fn split_v_perfects(text: &[u8]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let mut rest = text;
    while let Some(i) = find(b"_v", rest) {
        let (head, tail) = rest.split_at(i);
        out.extend_from_slice(head);
        let gap = tail[2..]
            .iter()
            .take_while(|&&c| c == b' ' || c == b'\t')
            .count();
        let fits = head.len() >= 2
            && head.from_end(2).is_ascii_lowercase()
            && matches!(head.from_end(1), b'a' | b'e' | b'i')
            && gap > 0
            && tail[2 + gap..].starts_with(b"perfstem");
        if fits {
            let vowel = out.pop().unwrap_or_default();
            out.extend([b'\t', vowel]);
            out.extend_from_slice(b"vperf");
            rest = &tail[2 + gap + b"perfstem".len()..];
        } else {
            out.extend_from_slice(b"_v");
            rest = &tail[2..];
        }
    }
    out.extend_from_slice(rest);
    out
}
