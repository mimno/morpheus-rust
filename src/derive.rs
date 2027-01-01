//! Looking up stems, including those of regularly derived verbs.
//!
//! The index lists the root of a regular verb (`3lu` for lu/w) with the name
//! of its derivation. The stems `lus`, `luq` and so on are recognized by taking
//! off derivational suffixes until a root is found that goes with them.

use crate::augment::{reduplicate, reduplicate_form, strip_augment, strip_reduplication};
use crate::consts::{flag::*, stemtype::*};
use crate::form::*;
use crate::greek::*;
use crate::keys::Target;
use crate::library::Library;
use crate::text::*;

const MAX_REDUPLICATIONS: usize = 4;
const MAX_REDUPLICATED_ROOTS: usize = 5;

/// What was taken off a stem before looking for its root.
#[derive(Default)]
struct Reduplication<'a> {
    /// Keys that describe it; empty if there was none.
    keys: &'a [u8],
    /// The reduplicated stem, if its vowel quantities were recovered.
    stem: &'a [u8],
}

fn spaced(s: &[u8]) -> Vec<u8> {
    let mut s = s.to_vec();
    colon_to_space(&mut s);
    s
}

/// Split at the first colon, which belongs to neither part.
pub fn split_colon(s: &[u8]) -> (&[u8], &[u8]) {
    match s.iter().position(|&c| c == b':') {
        Some(i) => (&s[..i], &s[i + 1..]),
        None => (s, b""),
    }
}

fn add_entry(out: &mut Vec<u8>, parts: &[&[u8]]) {
    if !out.is_empty() {
        cat_long(out, b" ");
    }
    cat_long(out, &parts.concat());
}

fn is_perfect(stemtype: u32) -> bool {
    matches!(stemtype & PPARTMASK, PP_PP | PP_PF | PP_FP)
}

fn ends_in_vowel(s: &[u8]) -> bool {
    s.iter()
        .rfind(|c| c.is_ascii_alphabetic())
        .is_some_and(|&c| is_vowel(c))
}

impl Library {
    /// The entries `marked:lemma:type:keys` of a stem, where `marked` is its
    /// spelling with all diacritics, if that is different. Diacritics that the
    /// index ignores are removed from `stem`.
    pub fn find_stem(&self, stem: &mut Word, nominal: bool) -> Vec<u8> {
        strip_quantity(stem);
        strip_diaeresis(stem);
        if nominal {
            return match stem.is_empty() {
                true => Vec::new(),
                false => self.noun_stems().find(stem).unwrap_or_default().to_vec(),
            };
        }
        let mut entries = self.verb_stem(stem).unwrap_or_default().to_vec();
        for more in [
            self.derived_stem(stem, &Reduplication::default()),
            self.reduplicated_stem(stem),
        ] {
            if !more.is_empty() {
                add_entry(&mut entries, &[&more]);
            }
        }
        entries
    }

    /// Entries of a verb root.
    fn root(&self, s: &[u8]) -> Option<&[u8]> {
        let mut key = Word::from(b"3");
        key.cat_word(s);
        strip_quantity(&mut key);
        strip_diaeresis(&mut key);
        self.verb_stem(&key)
    }

    fn reduplicated_stem(&self, stem: &Word) -> Vec<u8> {
        if is_cons(stem.at(0)) && self.lang.is_greek() {
            return match strip_reduplication(stem, b'e') {
                Some(bare) => self.derived_stem(
                    &bare,
                    &Reduplication {
                        keys: b"redupl",
                        stem: b"",
                    },
                ),
                None => Vec::new(),
            };
        }
        let mut entries = Vec::new();
        if stem.starts_with(b"e)")
            && !is_cons(stem.at(3))
            && !matches!(stem.at(2), b'z' | b'c' | b'y')
        {
            return entries;
        }
        for (bare, marked) in strip_augment(stem, MAX_REDUPLICATIONS, true, true) {
            let name: &[u8] = if bare.has(SYLL_AUGMENT) {
                b"syll_aug"
            } else {
                b"temp_aug"
            };
            let mut keys = [name, b" "].concat();
            keys.extend(self.keys.describe(&bare.info, b"\t", true));
            let found = self.derived_stem(
                &bare.text,
                &Reduplication {
                    keys: &keys,
                    stem: &marked,
                },
            );
            if !found.is_empty() {
                add_entry(&mut entries, &[&found]);
            }
        }
        entries
    }

    /// Entries for the ways to divide `stem` into a root and a suffix.
    fn derived_stem(&self, stem: &Word, redup: &Reduplication) -> Vec<u8> {
        let mut out = Vec::new();
        if let (Some(roots), Some(suffixes)) = (self.root(stem), self.deriv_ending(b"*")) {
            self.join_all(roots, stem, suffixes, b"", redup, &mut out);
        }
        for i in (1..stem.len()).rev() {
            let (root, suffix) = stem.split_at(i);
            if let Some(suffixes) = self.deriv_ending(suffix) {
                if let Some(roots) = self.root(root) {
                    self.join_all(roots, root, suffixes, suffix, redup, &mut out);
                }
            }
        }
        out
    }

    fn join_all(
        &self,
        roots: &[u8],
        root: &[u8],
        suffixes: &[u8],
        suffix: &[u8],
        redup: &Reduplication,
        out: &mut Vec<u8>,
    ) {
        for entry in keys(roots) {
            let (marked, rest) = split_colon(entry);
            let (lemma, root_keys) = split_colon(rest);
            let root_keys = spaced(root_keys);
            let mut spell = !marked.is_empty();
            let mut root = Word::from(if spell { marked } else { root });
            let mut suffix = suffix;
            if !redup.keys.is_empty() && is_vowel(root.at(0)) && redup.stem.is_empty() {
                let mut form = GkWord {
                    work_word: root,
                    ..Default::default()
                };
                let mut info = Info::default();
                self.keys
                    .scan(&root_keys, &mut form, Target::Separate(&mut info), None);
                form.info.dialect = info.dialect;
                let forms = reduplicate_form(&form, false, b'e');
                for f in forms.iter().take(MAX_REDUPLICATED_ROOTS) {
                    info.dialect = f.dialect;
                    let root_keys = self.keys.describe(&info, b" ", true);
                    let root = (&f.work_word[..], &root_keys[..]);
                    self.join(root, lemma, suffixes, suffix, redup, spell, out);
                }
                continue;
            }
            if !redup.stem.is_empty() {
                spell = true;
                root = redup.stem.into();
                suffix = b"";
            } else if !redup.keys.is_empty() {
                reduplicate(&mut root, false, b'e');
            }
            self.join(
                (&root, &root_keys),
                lemma,
                suffixes,
                suffix,
                redup,
                spell,
                out,
            );
        }
    }

    /// Add an entry for each of `suffixes` that goes with the root. `spell`
    /// says whether entries have to give the full spelling.
    #[allow(clippy::too_many_arguments)]
    fn join(
        &self,
        (root, root_keys): (&[u8], &[u8]),
        lemma: &[u8],
        suffixes: &[u8],
        suffix: &[u8],
        redup: &Reduplication,
        mut spell: bool,
        out: &mut Vec<u8>,
    ) {
        for entry in keys(suffixes) {
            let (marked, suffix_keys) = split_colon(entry);
            spell |= !marked.is_empty();
            let suffix = if marked.is_empty() { suffix } else { marked };
            let suffix_keys = spaced(suffix_keys);
            let Some(mut info) = self.suffix_fits(root, root_keys, suffix, &suffix_keys) else {
                continue;
            };
            let perfect = is_perfect(info.stemtype);
            let reduplicated = !redup.keys.is_empty();
            if (reduplicated && !perfect)
                || (!reduplicated && perfect && self.lang.is_greek())
                || (redup.keys.starts_with(b"syll_aug") && !info.has(SYLL_AUGMENT))
            {
                continue;
            }
            if reduplicated {
                info.flags.add(REDUPL);
                let word = &mut GkWord::default();
                self.keys
                    .scan(redup.keys, word, Target::Separate(&mut info), None);
            }
            let description = self.keys.describe(&info, b":", true);
            let spelling = if spell {
                [root, suffix].concat()
            } else {
                Vec::new()
            };
            add_entry(out, &[&spelling, b":", lemma, &description]);
        }
    }

    fn suffix_fits(
        &self,
        root: &[u8],
        root_keys: &[u8],
        suffix: &[u8],
        suffix_keys: &[u8],
    ) -> Option<Info> {
        if has_diaeresis(suffix) && !ends_in_vowel(root) {
            return None;
        }
        let mut info = self.combine_keys(suffix_keys, root_keys, true)?;
        info.flags.remove(IS_DERIV);
        if suffix.starts_with(b"a_") && !matches!(root.from_end(1), b'r' | b'e' | b'i') {
            let mut want = Info::default();
            let word = &mut GkWord::default();
            self.keys
                .scan(suffix_keys, word, Target::Separate(&mut want), None);
            if want.has(R_E_I_ALPHA) {
                return None;
            }
        }
        Some(info)
    }
}
