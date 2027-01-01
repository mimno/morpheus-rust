//! Deciding which endings a stem takes.

use crate::consts::{dialect::*, flag, stemtype::*};
use crate::form::*;
use crate::greek::*;
use crate::keys::Target;
use crate::library::Library;
use crate::text::*;
use std::cmp::Ordering;

/// What the flags of a stem and the first letters of an ending say about
/// whether they go together.
fn sounds_fit(want: &mut Info, have: &mut Info, text: &[u8], strict: bool) -> bool {
    use flag::*;
    if strict && want.has(ITERATIVE) && !have.has(ITERATIVE) {
        return false;
    }
    if want.has(UNCONTR_END) && have.has(CONTRACTED) {
        return false;
    }
    if want.has(NU_MOVABLE) && !have.has(NU_MOVABLE) && !want.has(IS_DERIV) {
        return false;
    }
    if text.at(0) == b'h'
        && !want.has(ENDS_IN_DIGAMMA)
        && (have.stemtype & (DECL1 | DECL2) != 0 || have.is_participle() || want.has(IS_DERIV))
    {
        if want.has(R_E_I_ALPHA) {
            if and_dialect(want.dialect, RHO_ETA_DIAL).is_none() {
                return want.is_verbal() && !want.has(IS_DERIV);
            }
            have.dialect = RHO_ETA_DIAL;
            want.flags.remove(R_E_I_ALPHA);
        }
    } else if text.starts_with(b"a_")
        && have.has(R_E_I_ALPHA)
        && (!want.has(R_E_I_ALPHA) || want.has(ENDS_IN_DIGAMMA))
    {
        return false;
    }
    if strict
        && [COMPARATIVE, SUPERLATIVE].contains(&want.form.degree)
        && have.form.degree != want.form.degree
    {
        return false;
    }
    !((have.has(LONG_PEN) && !want.has(LONG_PEN)) || (have.has(SHORT_PEN) && !want.has(SHORT_PEN)))
}

fn flags_fit(want: &Info, have: &Info) -> bool {
    use flag::*;
    let no_degrees = want.has(IRREG_COMP) || want.has(IRREG_SUPERL) || want.has(NO_COMP);
    if no_degrees && matches!(have.form.degree, COMPARATIVE | SUPERLATIVE) {
        return false;
    }
    want.has(IS_DERIV)
        || !((have.has(COMP_ONLY) && !want.has(HAS_PREVERB))
            || (have.has(NOT_IN_COMPOSITION) && want.has(HAS_PREVERB)))
}

/// Compare the wanted ending with the one at hand. A hyphen at the end of the
/// wanted ending means that only the beginning has to match.
fn compare_text(want: &[u8], have: &[u8], prefix: bool) -> i32 {
    if !prefix {
        return compare_letters(want, have);
    }
    let mut start = Word::new();
    let mut rest = have.iter();
    while start.len() < want.len() {
        match rest.next() {
            Some(&c) if c.is_ascii_alphabetic() || c == want[start.len()] => start.push(c),
            Some(_) => {}
            None => break,
        }
    }
    compare_letters(want, &start)
}

/// `Less` means that no ending after this one in the (sorted) table can match.
fn text_fits(want: &[u8], have: &[u8]) -> Ordering {
    let mut want = Word::from(want);
    if want.from_end(1) == SHORT_MARK {
        want.pop();
    }
    let prefix = want.from_end(1) == b'-';
    if prefix {
        want.pop();
    }
    strip_accents(&mut want);
    if want.is_empty() {
        return Ordering::Equal;
    }
    let order = compare_text(&want, have, prefix);
    if order == 0 {
        return Ordering::Equal;
    }
    let plain = |s: &[u8]| {
        let mut w = Word::from(s);
        strip_quantity(&mut w);
        strip_accents(&mut w);
        w
    };
    if order < 0 && plain(&want) != plain(have) {
        return Ordering::Less;
    }
    let marks_differ = has_quantity(have) != has_quantity(&want) || has_accent(have);
    if marks_differ && compare_text(&want, &plain(have), prefix) == 0 {
        Ordering::Equal
    } else {
        Ordering::Greater
    }
}

pub enum Match {
    Yes,
    No,
    /// Neither this nor any later ending.
    Past,
}

#[derive(Clone, Copy, PartialEq)]
pub struct Mode {
    /// Narrow down the description of the ending to what is wanted.
    pub write: bool,
    /// Require what is wanted to be stated, not just not contradicted.
    pub strict: bool,
}

impl Library {
    /// Does the ending `have` fit the description `want`?
    pub fn ending_fits(&self, want: &mut Piece, have: &mut Piece, mode: Mode) -> Match {
        let Mode { write, strict } = mode;
        let (mut w, h) = (want.form, have.form);
        // A category that is wanted but different, or missing in strict mode.
        let conflicts = |w: u8, h: u8| w != 0 && h != w && (h != 0 || strict);
        let disjoint = |w: u8, h: u8| w & h == 0 && (h != 0 || strict);
        if conflicts(w.mood, h.mood) {
            return Match::No;
        }
        let part = want.stemtype & PPARTMASK;
        if part == PP_PF {
            w.voice = ACTIVE;
        }
        let deponent = self.lang == Lang::Latin && w.voice == ACTIVE | MIDDLE;
        if deponent {
            if part == PP_SU {
                have.form.voice = w.voice;
            }
            if h.voice == ACTIVE && !matches!(h.mood, PARTICIPLE | GERUNDIVE) {
                return Match::No;
            }
        } else if w.voice != 0 {
            if disjoint(w.voice, h.voice) {
                return Match::No;
            }
            if write && w.voice & h.voice != 0 {
                have.form.voice = w.voice;
            }
        }
        if conflicts(w.tense, h.tense) {
            return Match::No;
        }
        if w.gender != 0 {
            let both = w.gender & h.gender;
            if h.gender != 0 && both == 0 {
                return Match::No;
            }
            if write {
                have.form.gender = if both != 0 { both } else { w.gender };
            }
        }
        if w.case != 0 {
            if disjoint(w.case, h.case) {
                return Match::No;
            }
            if write {
                have.form.case = w.case & h.case;
            }
        }
        if conflicts(w.person, h.person) || conflicts(w.number, h.number) {
            return Match::No;
        }
        if strict {
            match text_fits(&want.text, &have.text) {
                Ordering::Less => return Match::Past,
                Ordering::Greater => return Match::No,
                Ordering::Equal => {}
            }
        }
        if !sounds_fit(&mut want.info, &mut have.info, &have.text, strict)
            || and_dialect(have.dialect, want.dialect).is_none()
        {
            return Match::No;
        }
        if w.degree != 0 {
            if h.degree != 0 && w.degree != h.degree && strict {
                return Match::No;
            }
            if write {
                have.form.degree = w.degree;
            }
        }
        if flags_fit(want, have) {
            Match::Yes
        } else {
            Match::No
        }
    }

    /// Does `have` match a description of what to leave out?
    fn is_excluded(&self, avoid: &mut Piece, have: &mut Piece, strict: bool) -> bool {
        if avoid.dialect != 0 {
            if have.dialect == 0 {
                return false;
            }
            if and_dialect(avoid.dialect, have.dialect).is_some() {
                return true;
            }
        }
        let form = Form {
            degree: 0,
            ..avoid.form
        };
        if avoid.text.is_empty()
            && form == Form::default()
            && avoid.stemtype == 0
            && avoid.flags.is_empty()
        {
            return false;
        }
        matches!(
            self.ending_fits(
                avoid,
                have,
                Mode {
                    write: false,
                    strict
                }
            ),
            Match::Yes
        )
    }

    /// The endings that a stem takes. `keys` describes the stem and
    /// can restrict the endings; so do `ending`, the letters of the stem,
    /// whether it has a preverb, and the dialect.
    pub fn find_endings(
        &self,
        ending: Option<&[u8]>,
        keys: &[u8],
        stem: Option<&[u8]>,
        has_preverb: bool,
        dialect: i16,
    ) -> Vec<Piece> {
        let mut want = Piece::default();
        let mut avoid = Piece::default();
        let mut word = GkWord::default();
        self.keys.scan(
            keys,
            &mut word,
            Target::Separate(&mut want.info),
            Some(&mut avoid.info),
        );
        if want.stemtype == 0 {
            eprintln!(
                "morpheus: no stem type in {:?}",
                String::from_utf8_lossy(keys)
            );
            return Vec::new();
        }
        if let Some(e) = ending {
            want.text = e.into();
        }
        if let Some(s) = stem {
            describe_stem(s, &mut want.info);
        }
        want.dialect = if dialect != 0 {
            want.dialect | dialect
        } else {
            0
        };
        if has_preverb {
            want.flags.add(flag::HAS_PREVERB);
        }
        if want.has(flag::PERS_NAME) && want.form.number == 0 {
            want.form.number = SINGULAR;
        }
        if want.is_group_name() && want.form.number == 0 {
            want.form.number = PLURAL;
        }

        let mut found: Vec<Piece> = Vec::new();
        for have in self.endings(want.stemtype).iter() {
            let mut have = *have;
            let fits = self.ending_fits(
                &mut want,
                &mut have,
                Mode {
                    write: true,
                    strict: true,
                },
            );
            let excluded = self.is_excluded(&mut avoid, &mut have, false);
            if excluded || matches!(fits, Match::Past) {
                break;
            }
            if matches!(fits, Match::Yes) {
                have.stemtype = want.stemtype;
                let at = found.iter().rposition(|e| compare_info(e, &have) > 0);
                found.insert(at.map_or(0, |i| i + 1), have);
            }
        }
        found
    }

    /// Check `keys`, which describe an ending, against `want`, and narrow
    /// down `want` to what both allow.
    pub fn merge_keys(
        &self,
        keys: &[u8],
        want: &mut Piece,
        avoid: &mut Piece,
        same_deriv: bool,
    ) -> bool {
        let mut have = Piece::default();
        let mut word = GkWord::default();
        self.keys.scan(
            keys,
            &mut word,
            Target::Separate(&mut have.info),
            Some(&mut avoid.info),
        );
        if same_deriv && (want.derivtype == 0 || want.derivtype != have.derivtype) {
            return false;
        }
        let mode = Mode {
            write: false,
            strict: false,
        };
        if !matches!(self.ending_fits(want, &mut have, mode), Match::Yes)
            || self.is_excluded(avoid, &mut have, true)
        {
            return false;
        }
        let (w, h) = (&mut want.info.form, have.form);
        // Intersect bit sets; something stated beats nothing.
        let narrow = |w: &mut u8, h: u8| {
            if *w & h != 0 {
                *w &= h;
            } else if *w == 0 {
                *w = h;
            }
        };
        if h.voice != 0 {
            w.voice = h.voice;
        }
        narrow(&mut w.case, h.case);
        if h.number != 0 {
            w.number = h.number;
        }
        if h.person != 0 {
            w.person = h.person;
        }
        narrow(&mut w.gender, h.gender);
        if want.dialect & have.dialect != 0 {
            want.dialect &= have.dialect;
        } else if want.dialect == 0 {
            want.dialect = have.dialect;
        }
        want.flags.add_all(have.flags);
        true
    }

    /// Combine the keys of a stem with those of a derivational suffix.
    pub fn combine_keys(
        &self,
        stem_keys: &[u8],
        suffix_keys: &[u8],
        is_deriv: bool,
    ) -> Option<Info> {
        let mut want = Piece::default();
        if is_deriv {
            want.flags.add(flag::IS_DERIV);
        }
        let mut word = GkWord::default();
        self.keys
            .scan(stem_keys, &mut word, Target::Separate(&mut want.info), None);
        let mut suffix = Info::default();
        self.keys
            .scan(suffix_keys, &mut word, Target::Separate(&mut suffix), None);
        if !self.merge_keys(suffix_keys, &mut want, &mut Piece::default(), true) {
            return None;
        }
        for (w, s) in [
            (&mut want.info.form.tense, suffix.form.tense),
            (&mut want.info.form.mood, suffix.form.mood),
            (&mut want.info.form.voice, suffix.form.voice),
        ] {
            if s != 0 {
                *w = s;
            }
        }
        Some(want.info)
    }
}

/// Note features of a stem that decide between endings: whether it ends in
/// r, e or i, and for adjectives whether its last syllable is long.
fn describe_stem(stem: &[u8], info: &mut Info) {
    let last = stem
        .iter()
        .rposition(|c| c.is_ascii_alphabetic())
        .map_or(stem.at(0), |i| stem[i]);
    if (info.is_nominal()
        || info.is_adjectival()
        || info.is_participle()
        || info.has(flag::IS_DERIV))
        && matches!(last, b'r' | b'i' | b'e')
        && !info.has(flag::ENDS_IN_DIGAMMA)
    {
        info.flags.add(flag::R_E_I_ALPHA);
    }
    if info.is_adjectival() {
        if let Some(q) = quantity(stem, ULTIMA, false, false) {
            let p = syllable(stem, ULTIMA).unwrap_or(0);
            let long = q == Quantity::Long || long_by_position(&stem[p..]) || ends_in(stem, b"hi");
            info.flags.add(if long {
                flag::LONG_PEN
            } else {
                flag::SHORT_PEN
            });
        }
    }
}
