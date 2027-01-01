//! Sound changes within a form: vowel contraction and consonant euphony.

use crate::accent::{accent_recessive, join_accented};
use crate::consts::flag::*;
use crate::form::*;
use crate::greek::*;
use crate::library::Library;
use crate::preverb::Rule;
use crate::text::*;

/// The most results considered for one form.
const MAX_CONTRACTIONS: usize = 10;
const MAX_EUPHONIES: usize = 5;

impl Library {
    /// The possible contractions of the first vowels in `form` that contract.
    /// `skip` names dialects whose contractions are not wanted.
    pub fn contractions(&self, form: &Piece, skip: i16) -> Vec<Piece> {
        self.substitute(form, skip, self.vowel_rules(), MAX_CONTRACTIONS)
    }

    /// The results of the first consonant change that applies to `form`.
    pub fn euphonies(&self, form: &Piece, skip: i16) -> Vec<Piece> {
        self.substitute(form, skip, self.consonant_rules(), MAX_EUPHONIES)
    }

    fn substitute(&self, form: &Piece, skip: i16, rules: &[Rule], max: usize) -> Vec<Piece> {
        let mut found = Vec::new();
        for at in 0..form.text.len() {
            for (i, rule) in rules.iter().enumerate() {
                if found.len() >= max {
                    break;
                }
                // Rules for the same sequence are adjacent.
                if !found.is_empty() && i > 0 && rule.from != rules[i - 1].from {
                    return found;
                }
                found.extend(self.apply_rule(form, skip, rule, at));
            }
            if !found.is_empty() {
                break;
            }
        }
        found
    }

    fn apply_rule(&self, form: &Piece, skip: i16, rule: &Rule, at: usize) -> Option<Piece> {
        if skip & rule.info.dialect != 0 {
            return None;
        }
        let dialect = and_dialect(form.dialect, rule.info.dialect)?;
        let mut rest = Word::from(&form.text[at..]);
        let breath = breathing(&rest);
        strip_breath(&mut rest);

        let mut lost_accent = 0;
        if !rest.starts_with(&rule.from) {
            lost_accent = strip_accents(&mut rest);
            if lost_accent == 0 || !rest.starts_with(&rule.from) {
                return None;
            }
        }
        let mut out = *form;
        let w = &mut out.text;
        w.truncate(at);
        w.cat(&rule.to);
        w.cat(&rest[rule.from.len()..]);
        if lost_accent != 0 {
            let mut i = 0;
            while i < w.len() {
                if w[i] == SUBSCRIPT && w.at(i + 1) == LONG_MARK {
                    w.remove(i + 1);
                    i += 1;
                }
                i += 1;
            }
        } else if let Some(p) = (at + rule.to.len()).checked_sub(1) {
            if w.at(p) == SUBSCRIPT && w.at(p + 1) == ACUTE {
                w.swap(p, p + 1);
                if w.at(p + 2) == LONG_MARK {
                    w.remove(p + 2);
                }
            }
        }
        if let Some(b) = breath.filter(|_| self.lang != Lang::Latin) {
            add_breath(w, b);
        }
        out.dialect = dialect;
        out.region |= rule.info.region;
        out.flags.add_all(rule.info.flags);

        if lost_accent != 0 && !out.has(IS_DERIV) {
            if lost_accent + 1 == syllables(&out.text) {
                out.flags.add(SUFF_ACC);
            }
            out.flags.add(LOST_ACC);
            if out.is_verbal() && !out.is_participle() && !out.text.contains(&b'!') {
                if self.lang.is_greek() {
                    let (form, flags) = (out.form, out.flags);
                    accent_recessive(&mut out.text, &Info::default(), form, flags);
                }
            } else {
                self.accent_ending(&mut out);
            }
            out.flags.remove(LOST_ACC);
        }
        Some(out)
    }

    /// Accent an ending, or a whole word with its description. An `!` marks
    /// where the part that can be accented begins.
    pub fn accent_ending(&self, e: &mut Piece) {
        if !e.has(ENCLITIC) {
            let (prefix, mut rest) = match e.text.iter().position(|&c| c == b'!') {
                Some(p) => (Word::from(&e.text[..=p]), Word::from(&e.text[p + 1..])),
                None => (Word::new(), e.text),
            };
            e.text.clear();
            if !prefix.is_empty() {
                e.flags.add(NEEDS_ACCENT);
                e.flags.remove(ACCENT_OPTIONAL);
            }
            let whole_word = e.has(INDECLFORM);
            let had = e.flags;
            if !whole_word {
                e.flags.remove(STEM_ACC);
                e.flags.remove(SUFF_ACC);
            }
            let word = join_accented(
                &e.info,
                e.flags,
                e,
                &mut rest,
                e.form,
                !whole_word,
                self.lang,
            );
            if !word.is_empty() {
                e.text = prefix;
                e.text.cat(&word);
            }
            for f in [STEM_ACC, SUFF_ACC] {
                if had.has(f) {
                    e.flags.add(f);
                }
            }
        }
        e.flags.remove(ACCENT_OPTIONAL);
        e.flags.remove(NEEDS_ACCENT);
        if has_accent(&e.text) || syllables(&e.text) > 1 {
            e.flags.remove(STEM_ACC);
        }
    }
}
