//! Expanding verb entries into the stems of their principal parts.
//!
//! An entry gives the root of a verb and the way its stems are derived
//! (`:de:lu w_deriv`), and lists the principal parts that are not regular
//! (`;ao,-esa act`). The result lists one stem per line, ready to be indexed.

use crate::augment::reduplicate;
use crate::consts::{dialect::ATTIC, flag::*, stemtype::*};
use crate::endfile;
use crate::euphony::{add_nasal, merge_perfect_kappa};
use crate::form::*;
use crate::greek::*;
use crate::keys::{stem_class, Target};
use crate::library::Library;
use crate::matching::{Match, Mode};
use crate::preverb::{read_rules, Rule};
use crate::text::*;
use std::collections::HashMap;

/// Principal parts that an entry without any can list on its first line.
const PARTS: [&[u8]; 8] = [b"pr", b"fu", b"ao", b"pf", b"pp", b"ap", b"fp", b"p4"];

struct Conjugator<'a> {
    lib: &'a Library,
    suffixes: HashMap<Vec<u8>, Vec<Piece>>,
    /// Stem types of perfect passives, by the last letters of the stem.
    passives: Vec<Rule>,
    out: Vec<u8>,

    lemma: Vec<u8>,
    root: Word,
    /// The name of the derivation, and the keys that apply to the whole entry.
    deriv: Vec<u8>,
    entry_keys: Vec<u8>,
    /// The name of the current principal part.
    part: Vec<u8>,
    /// The stem lines that a following `@` line varies.
    last_stem: Vec<u8>,
    last_part: Vec<u8>,
    /// Is there a root that no principal part has been listed for?
    pending: bool,
}

/// A principal part to be formed.
struct Part {
    want: Piece,
    class: u32,
    suffix: Word,
    preverb: Word,
    other: Vec<u8>,
}

/// The line up to the end of its second word, with the commas in that word
/// replaced by spaces; and the rest of the line.
fn split_second(line: &[u8]) -> (Vec<u8>, &[u8]) {
    let (_, rest) = split_key(line).unwrap_or_default();
    let start = line.len() - rest.len();
    let n = rest.iter().position(|&c| is_space(c)).unwrap_or(rest.len());
    let mut head = line[..start + n].to_vec();
    comma_to_space(&mut head[start..]);
    (head, &rest[n..])
}

fn skip_word(s: &[u8], stop_at_comma: bool) -> &[u8] {
    let n = s
        .iter()
        .position(|&c| is_space(c) || (stop_at_comma && c == b','));
    let s = &s[n.unwrap_or(s.len())..];
    if stop_at_comma && s.at(0) == b',' {
        &s[1..]
    } else {
        s
    }
}

fn chop(s: &[u8]) -> &[u8] {
    &s[..s.len().saturating_sub(1)]
}

/// Commas to spaces in the first word.
fn open_first(s: &[u8]) -> Vec<u8> {
    let mut s = s.to_vec();
    let n = s.iter().position(|&c| is_space(c)).unwrap_or(s.len());
    comma_to_space(&mut s[..n]);
    s
}

impl<'a> Conjugator<'a> {
    fn new(lib: &'a Library) -> Self {
        let table = lib.read("rule_files/ppasslist.table").unwrap_or_default();
        Conjugator {
            lib,
            suffixes: HashMap::new(),
            passives: read_rules(&table, &lib.keys, false),
            out: Vec::new(),
            lemma: Vec::new(),
            root: Word::new(),
            deriv: Vec::new(),
            entry_keys: Vec::new(),
            part: Vec::new(),
            last_stem: Vec::new(),
            last_part: Vec::new(),
            pending: false,
        }
    }

    fn scan(&self, text: &[u8], word: &mut GkWord, info: &mut Info) {
        self.lib.keys.scan(text, word, Target::Separate(info), None);
    }

    fn is_regular(&self) -> bool {
        let mut info = Info::default();
        self.scan(&self.deriv, &mut GkWord::default(), &mut info);
        info.derivtype & REG_DERIV != 0
    }

    fn fits(&self, want: &Info, have: &Info, strict: bool) -> bool {
        let piece = |info: &Info| Piece {
            info: *info,
            text: Word::new(),
        };
        let mode = Mode {
            write: false,
            strict,
        };
        matches!(
            self.lib
                .ending_fits(&mut piece(want), &mut piece(have), mode),
            Match::Yes
        )
    }

    fn line(&mut self, line: &[u8]) {
        if line.starts_with(b":le:") {
            self.finish_entry(true);
            self.out.extend_from_slice(line);
            self.lemma = chop(line).get(4..).unwrap_or_default().to_vec();
            self.last_stem.clear();
            self.last_part.clear();
            self.deriv.clear();
        } else if line.starts_with(b":vs:") {
            self.pending = false;
            self.deriv.clear();
            self.last_stem = line.to_vec();
            self.out.extend_from_slice(line);
        } else if line.starts_with(b":aj:") || line.starts_with(b":no:") {
            self.pending = false;
            self.deriv.clear();
            self.out.extend_from_slice(line);
        } else if line.starts_with(b":de:") {
            self.finish_entry(true);
            self.root_line(line);
        } else if line[0] == b';' {
            self.part_line(line);
        } else if line[0] == b'@' {
            self.variant_line(line);
        } else {
            self.out.extend_from_slice(line);
        }
    }

    /// If no principal part was listed for a root, it has a present.
    fn finish_entry(&mut self, newline: bool) {
        // The original seems meant to do this for irregular verbs only, but
        // its test for those has no return value for the regular ones. The
        // published indices were built with it succeeding.
        if self.pending {
            self.form(b"pr ");
            if newline {
                self.out.push(b'\n');
            }
        }
        self.pending = false;
    }

    fn root_line(&mut self, line: &[u8]) {
        let text = line.strip_suffix(b"\n").unwrap_or(line);
        let (root, rest) = split_key(text).unwrap_or_default();
        let (first, rest) = split_key(rest).unwrap_or_default();
        self.root = root[4..].into();
        let mut first = first.to_vec();
        comma_to_space(&mut first);
        let (deriv, keys) = split_key(&first).unwrap_or_default();
        self.deriv = deriv.to_vec();
        self.entry_keys = keys.to_vec();
        if !keys.is_empty() {
            self.entry_keys.push(b' ');
        }
        self.entry_keys.extend_from_slice(rest);
        self.pending = true;
        if !self.is_regular() {
            self.out.push(b'-');
        }
        self.out.extend_from_slice(line);

        let part = split_key(rest).unwrap_or_default().0;
        let ends = part.len() <= 2 || part[2] == b',';
        if ends && PARTS.iter().any(|p| part.starts_with(p)) && !self.form(rest) {
            self.complain(rest);
        }
    }

    fn part_line(&mut self, line: &[u8]) {
        self.out.extend_from_slice(line);
        let (_, rest) = split_key(line).unwrap_or_default();
        let n = rest.iter().position(|&c| is_space(c)).unwrap_or(rest.len());
        self.last_part = line[..line.len() - rest.len() + n].to_vec();
        let text = chop(line).get(1..).unwrap_or_default();
        let n = text.iter().position(|&c| is_space(c)).unwrap_or(text.len());
        self.part = text[..n].to_vec();
        if self.is_irregular_part(text) || self.is_bare_root() {
            self.pending = false;
            if !self.form(text) {
                self.complain(text);
            }
        }
    }

    /// An `@` line, which gives other keys for the line above.
    fn variant_line(&mut self, line: &[u8]) {
        self.out.push(b'-');
        self.out.extend_from_slice(line);
        if self.deriv.is_empty() {
            self.vary_stem(&line[1..]);
            return;
        }
        self.pending = false;
        if !self.varies_part(&line[1..]) && !self.is_bare_root() {
            return;
        }
        let text = [
            &self.part,
            &b" "[..],
            chop(line).get(1..).unwrap_or_default(),
        ]
        .concat();
        if self.is_irregular_part(&text) && !self.form(&text) {
            self.complain(&text);
        }
    }

    /// Is the root no more than a breathing? Then every part has to be listed.
    fn is_bare_root(&self) -> bool {
        !self.root.iter().any(|c| c.is_ascii_alphabetic())
    }

    fn complain(&self, what: &[u8]) {
        eprintln!(
            "morpheus: {}: cannot form {} from {} ({})",
            String::from_utf8_lossy(&self.lemma),
            String::from_utf8_lossy(what).trim(),
            String::from_utf8_lossy(&self.root),
            String::from_utf8_lossy(&self.deriv),
        );
    }

    /// Does this principal part have to be listed? Those of regular
    /// derivations are recognized by rule, unless something is odd about them.
    fn is_irregular_part(&self, text: &[u8]) -> bool {
        let mut keys = skip_word(text, true);
        let skipped = text.len() - keys.len();
        if skipped > 0 && text[skipped - 1] == b',' && keys.at(0) == b'-' {
            keys = skip_word(keys, true);
        }
        let (mut entry, mut part) = (Info::default(), Info::default());
        let mut entry_text = [&self.deriv, &b" "[..], &self.entry_keys].concat();
        entry_text.push(b'\n');
        self.scan(&entry_text, &mut GkWord::default(), &mut entry);
        self.scan(&open_first(keys), &mut GkWord::default(), &mut part);
        entry.derivtype & REG_DERIV == 0
            || [N_INFIX, NO_REDUPL, PRES_REDUPL]
                .iter()
                .any(|&f| entry.has(f) || part.has(f))
            || part.has(SYLL_AUGMENT)
            || !self.fits(&entry, &part, false)
    }

    /// Write out the last `:vs:` line with other keys, if it does not cover
    /// them already.
    fn vary_stem(&mut self, keys: &[u8]) {
        let (head, rest) = split_second(&self.last_stem);
        let old = [&head, rest].concat();
        let new = [&head, keys].concat();
        let mut word = GkWord::default();
        let (mut want, mut have) = (Info::default(), Info::default());
        self.scan(keys, &mut word, &mut have);
        let augmented = have.has(SYLL_AUGMENT);
        self.scan(skip_word(&old, false), &mut word, &mut want);
        self.scan(skip_word(&new, false), &mut word, &mut have);
        if augmented || !self.fits(&want, &have, true) {
            self.out.extend_from_slice(&new);
            if new.last() != Some(&b'\n') {
                self.out.push(b'\n');
            }
        }
    }

    /// Do these keys add something to the last principal part?
    fn varies_part(&self, keys: &[u8]) -> bool {
        let (head, rest) = split_second(&self.last_part);
        let old = [&head, rest].concat();
        let new = [&head, keys].concat();
        let mut word = GkWord::default();
        let (mut want, mut have) = (Info::default(), Info::default());
        self.scan(skip_word(&old, true), &mut word, &mut want);
        self.scan(skip_word(&new, true), &mut word, &mut have);
        [SYLL_AUGMENT, N_INFIX, NO_REDUPL]
            .iter()
            .any(|&f| have.has(f))
            || !self.fits(&want, &have, true)
    }

    fn parse_part(&self, text: &[u8]) -> Part {
        let text = open_first(text);
        let (name, mut rest) = split_key(&text).unwrap_or_default();
        let mut suffix = Word::new();
        if rest.at(0) == b'-' {
            let (s, r) = split_key(rest).unwrap_or_default();
            suffix = s[1..].into();
            rest = r;
        }
        let keys = if self.entry_keys.is_empty() {
            rest.to_vec()
        } else {
            [&self.entry_keys, &b" "[..], rest].concat()
        };
        let mut word = GkWord::default();
        let mut want = Piece::default();
        let found = self
            .lib
            .keys
            .scan(&keys, &mut word, Target::Separate(&mut want.info), None);
        want.flags.add_all(word.preverb.flags);
        want.flags.add(IS_DERIV);
        want.text = word.ending.text;
        Part {
            want,
            class: stem_class(&[b"pp_", name].concat()).unwrap_or(u32::MAX),
            suffix,
            preverb: word.preverb.text,
            other: found.other,
        }
    }

    /// Form a principal part and write out its stem.
    fn form(&mut self, text: &[u8]) -> bool {
        let mut part = self.parse_part(text);
        if !self.suffixes.contains_key(&self.deriv) {
            let name = format!("derivs/out/{}.out", String::from_utf8_lossy(&self.deriv));
            let list = self
                .lib
                .read(&name)
                .and_then(|d| endfile::decode(&d))
                .unwrap_or_else(|e| {
                    eprintln!("morpheus: {e}");
                    Vec::new()
                });
            self.suffixes.insert(self.deriv.clone(), list);
        }
        for suffix in &self.suffixes[&self.deriv] {
            let t = suffix.stemtype;
            if ![PPARTMASK, ADJSTEM, NOUNSTEM]
                .iter()
                .any(|mask| t & mask == part.class)
            {
                continue;
            }
            if !part.suffix.is_empty() && suffix.text != part.suffix {
                let mut bare = suffix.text;
                strip_short_marks(&mut bare);
                if bare != part.suffix {
                    continue;
                }
            }
            if let Some((stem, info)) = self.derive(&mut part, *suffix) {
                let line = self.stem_line(&part, &stem, info);
                self.out.extend(line);
                return true;
            }
        }
        false
    }

    /// Join the root to `suffix`, if that suits the principal part.
    fn derive(&self, part: &mut Part, mut suffix: Piece) -> Option<(Word, Info)> {
        let want = &mut part.want;
        let class = suffix.stemtype & PPARTMASK;
        if want.dialect == 0 && suffix.text.is_empty() {
            want.dialect = ATTIC;
        }
        if want.stemtype != 0 && want.stemtype != suffix.stemtype
            || class == PP_PF && want.form.voice & MEDIO_PASS != 0
        {
            return None;
        }
        let mode = Mode {
            write: false,
            strict: false,
        };
        if matches!(self.lib.ending_fits(want, &mut suffix, mode), Match::No) {
            return None;
        }

        let mut stem = self.root;
        if want.has(PRES_REDUPL) {
            reduplicate(&mut stem, false, b'i');
        }
        if want.has(N_INFIX) {
            add_nasal(&mut stem);
        }
        if suffix.text.at(0) != STAR {
            let first = suffix.text.at(0);
            let last = stem.from_end(1);
            if is_vowel(first)
                && !is_diphthong(&suffix.text, 1)
                && is_vowel(last)
                && is_diphthong(&[last, first], 1)
            {
                add_accent(&mut suffix.text, DIAERESIS, 0);
            }
            if is_breath(self.root.at(0)) {
                stem = suffix.text;
                add_breath(&mut stem, self.root[0]);
            } else {
                stem.cat(&suffix.text);
                suffix.text = stem;
                if let Some(changed) = self.lib.euphonies(&suffix, 0).first() {
                    suffix = *changed;
                    stem = suffix.text;
                }
            }
        }
        if matches!(class, PP_PF | PP_PP | PP_FP) {
            if !want.has(NO_REDUPL) {
                reduplicate(&mut stem, want.has(SYLL_AUGMENT), b'e');
            }
            if suffix.derivtype & PRIM_DERIV != 0 {
                if class == PP_PF {
                    merge_perfect_kappa(&mut stem);
                } else if class == PP_PP {
                    self.join_passive(&mut stem, &mut suffix.info);
                }
            }
        }
        if dissimilate(&mut stem) {
            want.flags.add(DISSIMILATION);
        }

        if want.dialect != 0 {
            and_dialect(want.dialect, suffix.dialect)?;
            suffix.dialect = want.dialect;
        }
        suffix.flags.add_all(want.flags);
        suffix.flags.remove(IS_DERIV);
        suffix.flags.remove(R_E_I_ALPHA);
        let (w, s) = (want.form, &mut suffix.info.form);
        if w.voice != 0 {
            s.voice = match class {
                PP_AP if w.voice == MEDIO_PASS => PASSIVE,
                PP_FU | PP_AO if w.voice == MEDIO_PASS => MIDDLE,
                _ => w.voice,
            };
        }
        for (s, w) in [
            (&mut s.tense, w.tense),
            (&mut s.mood, w.mood),
            (&mut s.person, w.person),
            (&mut s.number, w.number),
        ] {
            if w != 0 {
                *s = w;
            }
        }
        suffix.domains = want.domains;
        Some((stem, suffix.info))
    }

    /// Drop the final consonant of a perfect passive stem; the stem type says
    /// what it was.
    fn join_passive(&self, stem: &mut Word, info: &mut Info) {
        if is_vowel(stem.from_end(1)) {
            return;
        }
        if let Some(rule) = self.passives.iter().find(|r| ends_in(stem, &r.from)) {
            stem.truncate(stem.len().saturating_sub(rule.from.len()));
            info.stemtype = self.lib.keys.value(&rule.to);
        }
    }

    fn stem_line(&self, part: &Part, stem: &[u8], mut info: Info) -> Vec<u8> {
        let root_preverb = info.has(ROOT_PREVERB);
        info.flags.remove(ROOT_PREVERB);
        let tag: &[u8] = match info.stemtype {
            t if t & PPARTMASK != 0 => b":vs:",
            t if t & ADJSTEM != 0 => b":aj:",
            t if t & NOUNSTEM != 0 => b":no:",
            _ => b":??:",
        };
        let mut line = [tag, stem, b" "].concat();
        line.extend(self.lib.keys.describe(&info, b" ", false));
        if !part.want.text.is_empty() {
            line.extend([b" end:", &part.want.text[..]].concat());
        }
        if !part.preverb.is_empty() {
            let tag: &[u8] = if root_preverb { b" rpb:" } else { b" pb:" };
            line.extend([tag, &part.preverb].concat());
        }
        if !part.other.is_empty() {
            line.extend([b" ", &part.other[..]].concat());
        }
        line.push(b'\n');
        line
    }
}

/// Conjugate all the verbs in `source`.
pub fn conjugate(lib: &Library, source: &[u8]) -> Vec<u8> {
    let mut c = Conjugator::new(lib);
    for (_, line) in lines(source, LONG) {
        c.line(line);
    }
    c.finish_entry(false);
    c.out
}
