//! Finding the possible analyses of a word.
//!
//! A word is divided into preverbs, stem and ending in all possible ways. Where
//! the indices know the stem and the ending, and their types agree, the word is
//! built again from its pieces; it is an analysis if the result is spelled and
//! accented like the original.
//!
//! The functions below pass one [`GkWord`] along and use its fields for the
//! division being tried. Some leave traces there that later steps see; the
//! results depend on that, so take care when reordering them.

use crate::augment::strip_augment;
use crate::consts::{dialect::*, flag::*, region::LACONIA, stemtype::*};
use crate::crasis;
use crate::derive::split_colon;
use crate::form::*;
use crate::generate::may_be_third_mono;
use crate::greek::*;
use crate::library::Library;
use crate::text::*;

/// No more than this many analyses are kept.
const MAX_ANALYSES: usize = 25;
const MAX_UNAUGMENTED: usize = 12;

const GREEK_ENCLITICS: &[(&str, u32)] = &[("per", NOUNSTEM | ADJSTEM)];

/// Enclitics written as one word with what precedes, and the stem types they
/// attach to if not all.
const LATIN_ENCLITICS: &[(&str, u32)] = &[
    ("que", 0),
    ("cumque", 0),
    ("cunque", 0),
    ("ne", 0),
    ("ve", 0),
    ("ue", 0),
    ("libet", 0),
    ("vis", 0),
    ("piam", 0),
    ("dem", 0),
    ("dum", 0),
    ("met", PRONOUN | PERS_PRON),
];

const ITALIAN_ENCLITICS: &[(&str, u32)] = &[
    ("glie", PPARTMASK),
    ("gli", PPARTMASK),
    ("mi", PPARTMASK),
    ("me", PPARTMASK),
    ("ci", PPARTMASK),
    ("ce", PPARTMASK),
    ("ti", PPARTMASK),
    ("te", PPARTMASK),
    ("vi", PPARTMASK),
    ("ve", PPARTMASK),
    ("lo", PPARTMASK),
    ("li", PPARTMASK),
    ("la", PPARTMASK),
    ("le", PPARTMASK),
    ("loro", PPARTMASK),
    ("ne", PPARTMASK),
    ("si", PPARTMASK),
    ("se", PPARTMASK),
];

#[derive(Clone, Copy, Debug)]
pub struct Options {
    /// Do not try a capitalized word without its capital.
    pub strict_case: bool,
    pub ignore_accents: bool,
    pub verbs_only: bool,
    /// Dialects to consider; 0 for all.
    pub dialects: i16,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            strict_case: true,
            ignore_accents: false,
            verbs_only: false,
            dialects: ALL_DIAL,
        }
    }
}

pub struct Analyzer<'a> {
    lib: &'a Library,
    options: Options,
    found: Vec<GkWord>,
    /// How many analyses have been found in all, and how many lemmas.
    pub analyses: usize,
    pub lemmas: usize,
}

/// `word` without `ending`, if something is left.
fn cut_ending(word: &[u8], ending: &str) -> Option<Word> {
    word.strip_suffix(ending.as_bytes())
        .filter(|s| !s.is_empty())
        .map(Word::from)
}

fn starts_with_diphthong(s: &[u8]) -> bool {
    is_diphthong(s, 1)
}

/// Spell out special characters for sounds: `!` is an h and `%` a capital H.
fn expand_sounds(word: &mut GkWord) {
    let mut last = 0;
    let mut i = 0;
    while i < word.work_word.len() {
        let c = word.work_word[i];
        if c == b'!' && is_vowel(last) && is_vowel(word.work_word.at(i + 1)) {
            word.work_word[i] = b's';
            word.info.flags.add(INTERV_S_TO_H);
            word.info.region |= LACONIA;
            i += 1;
        } else if c == b'!' || c == b'%' {
            word.work_word.edit_tail(i, |t| {
                t.remove(0);
                add_breath(t, ROUGH);
                if c == b'%' {
                    if let Some(first) = t.first_mut() {
                        first.make_ascii_uppercase();
                    }
                }
            });
            i += (c == b'!') as usize;
        } else {
            if c.is_ascii_alphabetic() {
                last = c;
            }
            i += 1;
        }
    }
}

impl<'a> Analyzer<'a> {
    pub fn new(lib: &'a Library, options: Options) -> Self {
        Analyzer {
            lib,
            options,
            found: Vec::new(),
            analyses: 0,
            lemmas: 0,
        }
    }

    fn is_latin(&self) -> bool {
        self.lib.lang == Lang::Latin
    }

    /// All analyses of a word, in the order they were found.
    pub fn analyze(&mut self, text: &[u8]) -> Vec<GkWord> {
        self.found.clear();
        if is_blank(text) || text.len() >= MAX_WORD {
            return Vec::new();
        }
        let mut word = GkWord {
            work_word: text.into(),
            raw_word: text.into(),
            ..Default::default()
        };
        word.info.dialect = self.options.dialects;
        if self.lib.lang != Lang::Italian {
            standardize(&mut word.work_word);
        }
        expand_sounds(&mut word);
        self.check_initial(&mut word);
        std::mem::take(&mut self.found)
    }

    /// Restore an elided first vowel.
    fn check_initial(&mut self, word: &mut GkWord) {
        let text = word.work_word;
        let Some(rest) = text.strip_prefix(b"'") else {
            self.check_dialects(word);
            return;
        };
        let mut attempt = |s: &mut Self, prefix: &[u8], rest: &[u8]| {
            word.work_word = prefix.into();
            word.work_word.cat_word(rest);
            s.check_dialects(word)
        };
        if !attempt(self, b"e)", rest) {
            let mut bare = Word::from(rest);
            strip_accents(&mut bare);
            attempt(self, b"e)/", &bare);
        }
        if !attempt(self, b"a)", rest) && !has_accent(&text) {
            attempt(self, b"a)/", rest);
        }
    }

    fn check_all(&mut self, word: &mut GkWord) -> bool {
        let mut hit = self.check_spellings(word);
        if !hit && self.found.is_empty() {
            hit = self.check_crasis(word);
        }
        hit
    }

    /// Check the word as it is, and then as an epic or poetic form without
    /// augment.
    fn check_dialects(&mut self, word: &mut GkWord) -> bool {
        self.check_all(word);
        if self.is_latin() {
            return !self.found.is_empty();
        }
        if and_dialect(word.dialect, HOMERIC | IONIC).is_some() || word.dialect & PROSE == 0 {
            let (dialect, flags) = (word.dialect, word.flags);
            let restore = |word: &mut GkWord| {
                word.info.dialect = dialect;
                word.info.flags = flags;
                word.stem.flags = flags;
            };
            word.flags.add(UNAUGMENTED);
            word.stem.flags.add(UNAUGMENTED);
            word.info.dialect |= IONIC | EPIC;
            let hit = self.check_all(word);
            restore(word);
            if !hit && word.dialect & (IONIC | PROSE) == 0 {
                word.flags.add(POETIC);
                word.flags.add(UNAUGMENTED);
                word.stem.flags.add(UNAUGMENTED);
                self.check_all(word);
                restore(word);
            }
        }
        !self.found.is_empty()
    }

    /// Check a word that may be two in one.
    fn check_crasis(&mut self, word: &mut GkWord) -> bool {
        let table = if self.is_latin() {
            word.work_word.make_ascii_lowercase();
            crasis::LATIN
        } else {
            crasis::GREEK
        };
        let text = word.work_word;
        let mut hit = false;
        for &(written, start, other, dialect) in table {
            let Some(rest) = text.strip_prefix(written.as_bytes()) else {
                continue;
            };
            let mut w = *word;
            w.work_word = start.as_bytes().into();
            w.work_word.cat_word(rest);
            w.crasis = other.as_bytes().into();
            w.info.dialect |= dialect;
            w.stem.dialect |= dialect;
            let before = self.found.len();
            if self.check_spellings(&mut w) {
                for a in &mut self.found {
                    a.info.dialect |= dialect;
                }
                hit = true;
            } else {
                self.found.truncate(before);
            }
        }
        hit
    }

    /// Run `check_spellings` on another spelling.
    fn respell(&mut self, word: &mut GkWord, text: Word) -> bool {
        word.work_word = text;
        self.check_spellings(word)
    }

    /// Check a word, and if it is not known, its spelling without capitals,
    /// without enclitics, and with other changes that Latin allows.
    ///
    /// The result says whether the last attempt succeeded. It can be false
    /// although there are analyses.
    fn check_spellings(&mut self, word: &mut GkWord) -> bool {
        let text = word.work_word;
        let hit = self.try_spellings(word, text);
        word.work_word = text;
        hit
    }

    fn try_spellings(&mut self, word: &mut GkWord, text: Word) -> bool {
        let mut hit = self.check_variants(word);
        if (text.at(0).is_ascii_uppercase() || text.at(0) == b'*') && !self.options.strict_case {
            if self.check_lowercase(word) {
                return true;
            }
            word.work_word = text;
            hit = false;
        }
        if text.from_end(1) == b'\'' {
            hit |= self.check_elision(word);
            if hit {
                return true;
            }
        }
        let enclitics = match self.lib.lang {
            Lang::Greek => GREEK_ENCLITICS,
            Lang::Latin => LATIN_ENCLITICS,
            Lang::Italian => ITALIAN_ENCLITICS,
        };
        for &(enclitic, types) in enclitics {
            if !self.found.is_empty() {
                break;
            }
            if let Some(host) = cut_ending(&word.work_word, enclitic) {
                hit |= self.respell(word, host);
                if types != 0 {
                    self.found.retain(|a| a.stemtype & types != 0);
                }
                if hit {
                    return true;
                }
                word.work_word = text;
            }
        }
        match self.lib.lang {
            Lang::Greek => hit,
            Lang::Latin => self.check_latin(word, text, hit),
            Lang::Italian => {
                let mut v = text;
                for c in v.iter_mut() {
                    *c = match *c {
                        b'u' => b'v',
                        b'U' => b'V',
                        c => c,
                    };
                }
                if self.found.is_empty() && v != text {
                    hit |= self.respell(word, v);
                }
                hit
            }
        }
    }

    fn check_lowercase(&mut self, word: &mut GkWord) -> bool {
        let w = &mut word.work_word;
        if self.lib.lang.is_greek() {
            lowercase(w);
            return self.check_variants(word);
        }
        w[..1].make_ascii_lowercase();
        if w[0] == b'v' && w.at(1).is_ascii_alphabetic() {
            w[0] = b'u';
        }
        if self.check_variants(word) {
            return true;
        }
        let w = &mut word.work_word;
        w.make_ascii_lowercase();
        for i in 0..w.len() {
            if w[i] == b'v' && !in_set(b"aeiou", w.at(i + 1)) {
                w[i] = b'u';
            }
        }
        if self.check_variants(word) {
            return true;
        }
        word.work_word[..1].make_ascii_uppercase();
        self.check_variants(word)
    }

    fn check_latin(&mut self, word: &mut GkWord, text: Word, mut hit: bool) -> bool {
        let chopped = |w: &Word, n: usize| Word::from(&w[..w.len() - n]);
        let ends = |w: &Word, endings: &[&str]| endings.iter().any(|e| cut_ending(w, e).is_some());

        // Forms of sum: amatast, amatust. When one of these attempts fails,
        // the next one starts from the shortened word.
        let w = word.work_word;
        if ends(&w, &["ast", "est", "umst", "amst", "emst", "omst"]) {
            hit = self.respell(word, chopped(&w, 2));
            if hit {
                return true;
            }
        }
        let w = word.work_word;
        if ends(&w, &["ust"]) {
            hit = self.respell(word, chopped(&w, 1));
            if hit {
                return true;
            }
        }
        let w = word.work_word;
        if ends(&w, &["ist", "ost"]) {
            hit |= self.respell(word, chopped(&w, 1));
            hit |= self.respell(word, chopped(&w, 2));
            if hit {
                return true;
            }
        }
        // viden for vides-ne
        let w = word.work_word;
        if self.found.is_empty() && ends(&w, &["n"]) {
            let mut s = w;
            s.set_last(1, b's');
            hit |= self.respell(word, s);
            hit |= self.respell(word, chopped(&w, 1));
            if hit {
                return true;
            }
        }

        // u for v, i for j
        if let Some(v) = self.consonant_u(&text) {
            hit = self.respell(word, v);
            if hit {
                return true;
            }
        }
        let mut w = text;
        if w.at(0) == b'I' {
            w[0] = b'J';
            hit = self.respell(word, w);
            if hit {
                return true;
            }
        }
        for i in 0..w.len() {
            if w[i] == b'i' && w.at(i + 2) != 0 && b"aeiou".contains(&w.at(i + 1)) {
                let mut j = w;
                j[i] = b'j';
                hit = self.respell(word, j);
                if hit {
                    return true;
                }
            }
        }

        // expecto for exspecto
        let mut w = word.work_word;
        if w.starts_with(b"ex") && matches!(w.at(2), b'c' | b'p' | b't') {
            w.insert(2, b's');
            hit = self.respell(word, w);
        }
        hit
    }

    /// Write v where u must be a consonant: between vowels, after a preverb and
    /// at the start of an ending. `None` if there is no such place.
    fn consonant_u(&self, text: &Word) -> Option<Word> {
        let vowel = |c: u8| in_set(b"aeiouAEIOU", c);
        let mut w = *text;
        if vowel(w.at(1)) {
            match w.at(0) {
                b'u' => w[0] = b'v',
                b'U' => w[0] = b'V',
                _ => {}
            }
        }
        for i in 1..w.len() {
            if w[i] == b'u' && vowel(w.at(i + 1)) {
                let rest = &w[i + 1..];
                if vowel(w[i - 1])
                    || self.lib.preverbs().is_spelling(&w[..i])
                    || self.lib.verb_ending(rest).is_some()
                    || self.lib.noun_ending(rest).is_some()
                {
                    w[i] = b'v';
                }
            }
        }
        (w != *text).then_some(w)
    }

    /// Check a word that ends in an apostrophe with each vowel that it might
    /// have lost.
    fn check_elision(&mut self, word: &mut GkWord) -> bool {
        let text = word.work_word;
        let Some((b'\'', stem)) = text.split_last() else {
            return false;
        };
        let mut hit = false;
        if stem.len() > 1 || matches!(stem, [b'q' | b'x' | b'f']) {
            // The stop was aspirated by the next word.
            let n = stem.len();
            let mut plain = text;
            match stem[n - 1] {
                b'q' => {
                    plain[n - 1] = b't';
                    if n > 1 && stem[n - 2] == b'x' {
                        plain[n - 2] = b'k';
                    }
                }
                b'x' => plain[n - 1] = b'k',
                b'f' => plain[n - 1] = b'p',
                _ => {}
            }
            if plain != text {
                word.work_word = plain;
                hit |= self.check_elision(word);
            }
        }
        let flags = word.flags;
        for vowel in [b"a" as &[u8], b"i", b"o", b"e", b"ai"] {
            if vowel != b"e" && syllables(stem) == 0 {
                continue;
            }
            let mut w = Word::from(stem);
            w.cat_word(vowel);
            if !has_accent(&w) {
                w.cat_word(b"/");
            }
            if vowel[0] != b'e' && vowel[0] != b'o' {
                w.cat_word(b"^");
            }
            if vowel == b"ai" {
                word.flags.add(POETIC);
            }
            hit |= self.respell(word, w);
            word.flags = flags;
        }
        word.work_word = text;
        if !hit && syllables(&text) > 0 {
            // An accent on the last syllable may come from the lost vowel.
            let mut bare = text;
            if strip_accents(&mut bare) == ULTIMA + 1 {
                word.work_word = bare;
                hit = self.check_elision(word);
                word.work_word = text;
            }
        }
        hit
    }

    /// Check a word, and if it is not known, two dialectal spellings.
    fn check_variants(&mut self, word: &mut GkWord) -> bool {
        if self.check_word(word) {
            return true;
        }
        if !self.lib.lang.is_greek() {
            return false;
        }
        let text = word.work_word;
        let mut hit = false;
        if let Some(i) = find(b"cu", &text) {
            word.work_word[i] = b's';
            hit = self.check_indeclinable(word);
            hit |= self.check_nominal(word);
        }
        if let (false, Some(i)) = (hit, find(b"tt", &text)) {
            word.work_word = text;
            word.work_word[i] = b's';
            word.work_word[i + 1] = b's';
            hit = self.check_variants(word);
        }
        word.work_word = text;
        hit
    }

    fn check_word(&mut self, word: &mut GkWord) -> bool {
        let mut hit = false;
        if !word.stem.has(UNAUGMENTED) {
            hit |= self.check_indeclinable(word);
        }
        if !word.stem.has(UNAUGMENTED) {
            hit |= self.check_nominal(word);
        }
        self.check_verb(word) || hit
    }

    // ---- indeclinable and nominal forms ---------------------------------

    fn check_indeclinable(&mut self, word: &mut GkWord) -> bool {
        if self.options.verbs_only {
            return false;
        }
        let text = word.work_word;
        let mut key = Word::from(b"2");
        key.cat_word(&text);
        strip_quantity(&mut key);
        strip_diaeresis(&mut key);
        strip_accents(&mut key);
        let lib = self.lib;
        let mut hit = false;
        for entry in keys(lib.noun_stems().find(&key).unwrap_or_default()) {
            let (spelling, rest) = split_colon(entry);
            let (lemma, description) = split_colon(rest);
            word.lemma = lemma.into();
            word.stem.text = if spelling.is_empty() {
                text
            } else {
                spelling.into()
            };
            let mut description = description.to_vec();
            colon_to_space(&mut description);
            let forms = lib.irregular_forms(word, &description, true);
            hit |= self.compare_forms(word, &forms);
        }
        hit
    }

    fn check_nominal(&mut self, word: &mut GkWord) -> bool {
        if self.options.verbs_only {
            return false;
        }
        let text = word.work_word;
        let mut hit = self.check_noun_ending(word, &text, &[STAR]);
        for i in 0..text.len() {
            hit |= self.check_noun_ending(word, &text[..i], &text[i..]);
        }
        hit
    }

    fn check_noun_ending(&mut self, word: &mut GkWord, stem: &[u8], ending: &[u8]) -> bool {
        word.stem.text = stem.into();
        word.ending.text = ending.into();
        strip_accents(&mut word.ending.text);
        let lib = self.lib;
        let Some(types) = lib.noun_ending(&word.ending.text) else {
            return false;
        };
        let mut stem = Piece {
            text: word.stem.text,
            ..Default::default()
        };
        strip_accents(&mut stem.text);
        let entries = self.stem_entries(&mut stem.text, types, true);
        self.check_entries(word, &stem, &entries)
    }

    // ---- stems ----------------------------------------------------------

    /// The entries `lemma:spelling:type:keys` of a stem whose stem type is
    /// among `types`.
    fn stem_entries(&self, stem: &mut Word, types: &[u8], nominal: bool) -> Vec<u8> {
        let mut out = Vec::new();
        for entry in keys(&self.lib.find_stem(stem, nominal)) {
            let (spelling, rest) = split_colon(entry);
            let (lemma, rest) = split_colon(rest);
            let (stemtype, description) = split_colon(rest);
            if find(stemtype, types).is_some() {
                if !out.is_empty() {
                    cat_long(&mut out, b" ");
                }
                let spelling = if spelling.is_empty() {
                    &stem[..]
                } else {
                    spelling
                };
                cat_long(
                    &mut out,
                    &[lemma, spelling, stemtype, description].join(&b':'),
                );
            }
        }
        out
    }

    fn check_entries(&mut self, word: &mut GkWord, stem: &Piece, entries: &[u8]) -> bool {
        let mut hit = false;
        for entry in keys(entries) {
            hit |= self.check_entry(word, stem, entry);
        }
        hit
    }

    /// Generate the forms of a dictionary entry that have the ending of `word`.
    fn check_entry(&mut self, word: &mut GkWord, stem: &Piece, entry: &[u8]) -> bool {
        let saved = *word;
        let preverb = word.preverb.text;
        word.stem = *stem;
        if stem.has(SYLL_AUGMENT) {
            word.stem.flags.remove(SYLL_AUGMENT);
            word.flags.add(SYLL_AUGMENT);
        } else {
            word.flags.remove(SYLL_AUGMENT);
        }
        let (lemma, rest) = split_colon(entry);
        let (spelling, description) = split_colon(rest);
        word.lemma = lemma.into();
        word.stem.text = spelling.into();

        // The preverb of the entry has to be the last one of the word.
        let required = find(b"pb:", description)
            .filter(|&i| i == 0 || description[i - 1] != b'r')
            .map(|i| &description[i + 3..]);
        let mut description = description.to_vec();
        if let Some(required) = required {
            if preverb.is_empty() {
                return false;
            }
            let required = required.strip_suffix(b":").unwrap_or(required);
            if !preverb.ends_with(required) {
                restore_pieces(word, &saved);
                return false;
            }
        }
        if !preverb.is_empty() {
            cat_long(&mut description, b":pb:");
            cat_long(&mut description, &preverb);
        }
        colon_to_space(&mut description);

        let lib = self.lib;
        let mut forms = lib.stem_forms(word, &description);
        if forms.is_empty()
            && (word.has(SUFF_ACC)
                || syllables(&word.stem.text) == 0
                || may_be_third_mono(word.stemtype, &word.stem.text, &word.ending.text))
        {
            strip_accents(&mut word.ending.text);
            forms = lib.stem_forms(word, &description);
        }
        if forms.is_empty() {
            *word = saved;
            return false;
        }
        let hit = self.compare_forms(word, &forms);
        restore_pieces(word, &saved);
        hit
    }

    // ---- verbs ----------------------------------------------------------

    fn check_verb(&mut self, word: &mut GkWord) -> bool {
        let text = word.work_word;
        let mut hit = false;
        // Accents are left out of the first part.
        let mut head = Word::new();
        let mut i = 0;
        while i < text.len() {
            word.stem.text = text[i..].into();
            word.raw_preverb = head;
            hit |= self.check_irregular_verb(word);
            word.preverb.text.clear();
            word.raw_preverb.clear();
            word.stem.text = head;
            word.ending.text = text[i..].into();
            hit |= self.check_verb_ending(word);
            head.push(text[i]);
            i += 1;
            while i < text.len()
                && !text[i].is_ascii_alphabetic()
                && !matches!(text[i], b'|' | b'(' | b')')
            {
                i += 1;
            }
        }
        if !hit {
            word.preverb.text.clear();
            word.ending.text = (&[STAR]).into();
            word.stem.text = text;
            hit = self.check_verb_ending(word);
        }
        hit
    }

    fn check_verb_ending(&mut self, word: &GkWord) -> bool {
        let mut ending = word.ending.text;
        strip_accents(&mut ending);
        strip_quantity(&mut ending);
        let lib = self.lib;
        let Some(types) = lib.verb_ending(&ending) else {
            return false;
        };
        let mut w = *word;
        strip_accents(&mut w.stem.text);
        self.check_preverbs(&mut w, types)
    }

    /// Check the stem as it is and with each preverb that it may start with.
    fn check_preverbs(&mut self, word: &mut GkWord, types: &[u8]) -> bool {
        let mut hit = self.check_breathings(word, types);
        let text = word.stem.text;
        let preverbs = self.lib.preverbs();
        for i in 1..=text.len() {
            word.raw_preverb = text[..i].into();
            word.stem.text = text[i..].into();
            if is_accent(text.at(i)) {
                continue;
            }
            let mut w = *word;
            let found =
                preverbs.recognize(&w.raw_preverb, &mut w.preverb.text, &mut w.preverb.info);
            if !found
                || w.stem.text.is_empty()
                || !preverbs.can_precede(
                    &w.raw_preverb,
                    &mut w.stem.text,
                    w.info.dialect,
                    &mut w.preverb.info.flags,
                )
            {
                continue;
            }
            let prose = w.dialect & PROSE != 0;
            if w.preverb.has(APOCOPE) && prose {
                continue;
            }
            if has_double_consonant(&w.stem.text) {
                if prose || and_dialect(w.dialect, EPIC).is_none() {
                    continue;
                }
                w.stem.text.remove(0);
                w.preverb.flags.add(DOUBLED_CONS);
                // The original adds the number of a flag to the dialects here.
                w.stem.dialect |= EPIC | POETIC as i16;
            }
            hit |= self.check_breathings(&mut w, types);
        }
        hit
    }

    /// Check a stem, supplying a breathing if it needs one.
    fn check_breathings(&mut self, word: &mut GkWord, types: &[u8]) -> bool {
        let text = word.stem.text;
        let greek = self.lib.lang.is_greek();
        let breath = breathing(&text);
        if greek && text.at(0) == b'r' && breath.is_none() {
            word.stem.text.insert(1, ROUGH);
            return self.check_stem(word, types);
        }
        if greek && is_vowel(text.at(0)) && breath.is_none() {
            let mut hit = self.check_both_breathings(word, &text, types);
            if !hit && starts_with_diphthong(&word.stem.text) {
                let mut divided = Word::from(&text[..2.min(text.len())]);
                strip_diaeresis(&mut divided);
                divided.push(DIAERESIS);
                divided.cat(text.get(2..).unwrap_or_default());
                hit = self.check_both_breathings(word, &divided, types);
                word.stem.text = text;
            }
            return hit;
        }
        if self.check_stem(word, types) {
            return true;
        }
        let mut hit = false;
        if !self.is_latin()
            && !word.raw_preverb.is_empty()
            && starts_with_diphthong(&word.stem.text)
        {
            let mut divided = word.stem.text;
            strip_breath(&mut divided);
            divided.insert(1, DIAERESIS);
            if let Some(b) = breathing(&word.stem.text) {
                add_breath(&mut divided, b);
            }
            word.stem.text = divided;
            hit = self.check_stem(word, types);
            word.stem.text = text;
        }
        if !hit
            && !word.preverb.text.is_empty()
            && breath == Some(SMOOTH)
            && and_dialect(word.dialect, IONIC).is_some()
            && !self.is_latin()
        {
            // Ionic does not aspirate the preverb before a rough breathing.
            word.flags.add(UNASP_PREVERB);
            word.stem.text = text;
            strip_breath(&mut word.stem.text);
            add_breath(&mut word.stem.text, ROUGH);
            hit = self.check_stem(word, types);
            word.stem.text = text;
            word.flags.remove(UNASP_PREVERB);
        }
        hit
    }

    fn check_both_breathings(&mut self, word: &mut GkWord, text: &Word, types: &[u8]) -> bool {
        word.stem.text = *text;
        add_breath(&mut word.stem.text, ROUGH);
        let mut hit = self.check_stem(word, types);
        word.stem.text = *text;
        add_breath(&mut word.stem.text, SMOOTH);
        let unaspirated = word.preverb.has(UNASP_PREVERB);
        word.preverb.flags.remove(UNASP_PREVERB);
        hit |= self.check_stem(word, types);
        if unaspirated {
            word.preverb.flags.add(UNASP_PREVERB);
        }
        hit
    }

    /// Check a verb stem, with and without its augment.
    fn check_stem(&mut self, word: &mut GkWord, types: &[u8]) -> bool {
        let mut stems = Vec::new();
        let entries = self.stem_entries(&mut word.stem.text, types, false);
        let text = word.stem.text;
        stems.push((
            Piece {
                text,
                ..Default::default()
            },
            entries,
        ));
        if !is_cons(text.at(0)) {
            for (mut stem, _) in strip_augment(&text, MAX_UNAUGMENTED, true, false) {
                let entries = self.stem_entries(&mut stem.text, types, false);
                stems.push((stem, entries));
            }
        }
        let text = word.stem.text;
        let mut hit = false;
        for (stem, entries) in &stems {
            hit |= self.check_entries(word, stem, entries);
        }
        if !hit {
            word.stem.text = text;
        }
        hit
    }

    // ---- irregular verbs ------------------------------------------------

    /// Check the form in `word.stem` with the preverb in `word.raw_preverb`
    /// against the irregular verb forms.
    fn check_irregular_verb(&mut self, word: &GkWord) -> bool {
        let mut w = *word;
        let raw = w.raw_preverb;
        w.preverb.flags = Flags::default();
        w.preverb.text.clear();
        if !raw.is_empty() {
            let preverbs = self.lib.preverbs();
            if !preverbs.recognize(&raw, &mut w.preverb.text, &mut w.preverb.info) {
                return false;
            }
            w.stem.flags.add(HAS_PREVERB);
            if w.preverb.has(APOCOPE) && and_dialect(w.dialect, PROSE).is_some_and(|d| d > 0) {
                return false;
            }
            let flags = &mut w.preverb.info.flags;
            if !preverbs.can_precede(&raw, &mut w.stem.text, w.info.dialect, flags) {
                return false;
            }
        }
        let flags = w.preverb.flags;
        w.stem.flags.add_all(flags);

        let lib = self.lib;
        let lookup = |form: &Word| -> &'a [u8] {
            let mut key = Word::from(b"1");
            key.cat_word(form);
            strip_meta(&mut key);
            strip_accents(&mut key);
            lib.verb_stem(&key).unwrap_or_default()
        };
        let text = w.stem.text;
        if raw.is_empty() || is_cons(text.at(0)) || self.is_latin() {
            let entries = lookup(&text);
            if !entries.is_empty() {
                return self.check_irregular_entries(&w, entries);
            }
        }
        if !is_vowel(text.at(0)) {
            return false;
        }
        let with_breath = |breath: u8| {
            let mut w = text;
            add_breath(&mut w, breath);
            lookup(&w)
        };
        let (mut smooth, mut rough): (&[u8], &[u8]) = (b"", b"");
        if breathing(&text).is_some() {
            smooth = lookup(&text);
        } else {
            let greek_order = !self.is_latin() && !is_aspirate(raw.from_end(1));
            if greek_order || raw.ends_with(b"mf") {
                smooth = with_breath(SMOOTH);
            }
            if lib.lang.is_greek() && !raw.is_empty() {
                rough = with_breath(ROUGH);
            }
        }
        let hit = self.check_irregular_entries(&w, rough);
        self.check_irregular_entries(&w, smooth) || hit
    }

    fn check_irregular_entries(&mut self, word: &GkWord, entries: &[u8]) -> bool {
        let mut hit = false;
        for entry in keys(entries) {
            let (spelling, rest) = split_colon(entry);
            let (lemma, description) = split_colon(rest);
            let mut w = *word;
            w.lemma = lemma.into();
            let mut description = description.to_vec();
            colon_to_space(&mut description);
            if !w.preverb.text.is_empty() {
                cat_long(&mut description, b" pb:");
                cat_long(&mut description, &w.preverb.text);
            }
            let mut stem = w;
            if spelling.is_empty() {
                strip_accents(&mut stem.stem.text);
                strip_quantity(&mut stem.stem.text);
                strip_diaeresis(&mut stem.stem.text);
            } else {
                stem.stem.text = spelling.into();
            }
            let forms = self.lib.irregular_forms(&mut stem, &description, false);
            hit |= self.compare_forms(&w, &forms);
        }
        hit
    }

    // ---- results --------------------------------------------------------

    /// Add an analysis for each of `forms` that is spelled like `word`.
    fn compare_forms(&mut self, word: &GkWord, forms: &[GkWord]) -> bool {
        let mut written = word.work_word;
        strip_extra_breaths(&mut written);
        strip_diaeresis(&mut written);
        strip_quantity(&mut written);
        let mut without_acute = written;
        strip_alternate(&mut without_acute, ACUTE);
        let compound = forms.first().is_some_and(|f| !f.preverb.text.is_empty());

        let mut hit = false;
        for form in forms.iter().take_while(|f| !f.work_word.is_empty()) {
            let mut text = form.work_word;
            let mut want = written;
            if self.options.ignore_accents {
                want = without_acute;
                strip_accents(&mut want);
                strip_accents(&mut text);
            } else if form.stem.has(ENCLITIC) && !compound {
                want = without_acute;
            }
            strip_extra_breaths(&mut text);
            strip_extra_accents(&mut text);
            if text.from_end(1) == LONG_MARK && word.work_word.from_end(1) == SHORT_MARK {
                continue;
            }
            strip_diaeresis(&mut text);
            strip_meta(&mut text);
            let wrong_place = if compound {
                NOT_IN_COMPOSITION
            } else {
                COMP_ONLY
            };
            if compare(&text, &want) == 0 && !form.stem.has(wrong_place) {
                hit |= self.add_analysis(word, form);
            }
        }
        hit
    }

    fn add_analysis(&mut self, word: &GkWord, form: &GkWord) -> bool {
        if self.found.len() >= MAX_ANALYSES {
            eprintln!(
                "morpheus: {}: more than {MAX_ANALYSES} analyses",
                String::from_utf8_lossy(&word.raw_word)
            );
            return false;
        }
        let pieces = [&form.preverb, &form.augment, &form.stem, &form.ending];
        let mut a = *form;
        a.info = Info {
            form: form.form,
            region: form.region,
            stemtype: form.stemtype,
            derivtype: form.derivtype,
            flags: form.flags,
            dialect: pieces.iter().fold(0, |d, p| d | p.dialect),
            ..Default::default()
        };
        for piece in [&form.preverb, &form.stem, &form.ending] {
            a.flags.add_all(piece.flags);
        }
        a.entry = form.lemma;
        a.lemma = self.compound_lemma(form);

        if form.preverb.has(APOCOPE) && word.dialect & HOMERIC != 0 {
            a.info.dialect |= HOMERIC;
        }
        if form.preverb.has(UNASP_PREVERB) && breathing(&form.stem.text) == Some(ROUGH) {
            if and_dialect(form.preverb.dialect, IONIC).is_none() {
                return false;
            }
            a.info.dialect = and_dialect(a.dialect, IONIC).unwrap_or(-1);
        }
        if !self.is_latin() && form.stem.has(UNAUGMENTED) {
            if a.dialect == 0 {
                a.info.dialect = HOMERIC | IONIC;
            }
            if form.form.mood != INDICATIVE {
                return false;
            }
        }

        if let Some(same) = self.found.iter_mut().find(|b| is_same(&a, b)) {
            if same.dialect != 0 {
                same.info.dialect |= a.dialect;
            }
            return false;
        }
        self.analyses += 1;
        self.lemmas += self.found.iter().all(|b| b.lemma != a.lemma) as usize;
        self.found.push(a);
        true
    }

    /// The lemma with its preverbs: `a)na/-lu/w`, or the lemma of the compound
    /// if it is listed.
    fn compound_lemma(&self, form: &GkWord) -> Word {
        if form.preverb.text.is_empty() {
            return form.lemma;
        }
        let whole = [&form.preverb.text, &b"-"[..], &form.lemma].concat();
        let mut start = 0;
        loop {
            match self.lib.compound_verb(&whole[start..]) {
                Some(lemma) if !lemma.is_empty() => {
                    let head = &whole[..start.saturating_sub(1)];
                    let parts = [head, lemma];
                    return parts[head.is_empty() as usize..].join(&b'-')[..].into();
                }
                _ => {}
            }
            match whole[start..].iter().position(|&c| c == b',') {
                Some(i) => start += i + 1,
                None => return whole[..].into(),
            }
        }
    }
}

fn restore_pieces(word: &mut GkWord, saved: &GkWord) {
    word.preverb = saved.preverb;
    word.augment = saved.augment;
    word.stem = saved.stem;
    word.ending = saved.ending;
}

fn has_double_consonant(s: &[u8]) -> bool {
    let c = s.at(0);
    c != b'r' && is_cons(c) && c == s.at(1) && !is_cons(s.at(2))
}

/// Do two analyses differ in nothing but dialect?
fn is_same(a: &GkWord, b: &GkWord) -> bool {
    a.lemma == b.lemma
        && a.augment.text == b.augment.text
        && a.preverb.text == b.preverb.text
        && a.work_word == b.work_word
        && a.ending.text == b.ending.text
        && a.form == b.form
        && a.stem.has(R_E_I_ALPHA) == b.stem.has(R_E_I_ALPHA)
        && a.stemtype == b.stemtype
}
