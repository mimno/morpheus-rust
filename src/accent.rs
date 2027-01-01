//! Placing the accent of a Greek word.

use crate::consts::{flag, stemtype};
use crate::form::*;
use crate::greek::*;
use crate::text::*;

/// Is a word with an accented, long last syllable circumflexed?
fn takes_final_circumflex(ending: &Info, form: Form) -> bool {
    if ending.has(flag::NO_CIRCUMFLEX) {
        return false;
    }
    ending.has(flag::CONTRACTED)
        || (!ending.has(flag::ENCLITIC) && form.case & (ACCUSATIVE | NOMINATIVE) == 0)
}

/// Is the accent of this form fixed on the last syllable but one?
pub fn has_fixed_penult(info: &Info, form: Form) -> bool {
    if form.case == VOCATIVE
        && form.number == SINGULAR
        && info.stemtype & stemtype::DECL3 != 0
        && info.has(flag::PERS_NAME)
    {
        return false;
    }
    info.has(flag::STEM_ACC)
        || (form.voice == ACTIVE
            && form.mood == PARTICIPLE
            && form.gender == NEUTER
            && form.number == SINGULAR
            && matches!(form.case, NOMINATIVE | ACCUSATIVE))
        || (form.voice & MEDIO_PASS != 0 && form.mood == INFINITIVE && form.tense == PERFECT)
}

fn is_long(w: &[u8], syll: usize, is_ending: bool, is_oblique: bool) -> bool {
    quantity(w, syll, is_ending, is_oblique) == Some(Quantity::Long)
}

fn accent_syllable(w: &mut Word, accent: u8, syll: usize) {
    if let Some(p) = syllable(w, syll) {
        add_accent(w, accent, p);
    }
}

/// Accent `word` as far from the end as the rules allow. `ending` describes
/// the ending, `form` the whole word.
pub fn accent_recessive(word: &mut Word, ending: &Info, form: Form, flags: Flags) {
    if has_accent(word) || syllables(word) == 0 {
        return;
    }
    let optional = flags.has(flag::ACCENT_OPTIONAL);
    if is_long(word, ULTIMA, true, false) {
        if syllable(word, PENULT).is_some() {
            accent_syllable(word, ACUTE, PENULT);
        } else if !optional {
            let circumflex = takes_final_circumflex(ending, ending.form);
            accent_syllable(word, if circumflex { CIRCUMFLEX } else { ACUTE }, ULTIMA);
        }
    } else if syllable(word, ANTEPENULT).is_some() && !has_fixed_penult(ending, form) {
        accent_syllable(word, ACUTE, ANTEPENULT);
    } else if !optional {
        accent_last_two(word, flags, false);
    }
}

/// Accent the penult, or the only syllable, of a word with a short ultima.
fn accent_last_two(word: &mut Word, flags: Flags, is_oblique: bool) {
    let circumflex = is_long(word, PENULT, true, is_oblique) && !flags.has(flag::ENCLITIC);
    let syll = if syllable(word, PENULT).is_some() {
        PENULT
    } else {
        ULTIMA
    };
    accent_syllable(word, if circumflex { CIRCUMFLEX } else { ACUTE }, syll);
}

/// Accent a word with no other accent information.
pub fn accent_simply(word: &mut Word) {
    accent_recessive(word, &Info::default(), Form::default(), Flags::default());
}

/// Accent `w`, which is a word or the part of one that can carry the accent.
fn accent_nominal(w: &mut Word, ending: &Info, form: Form, is_oblique: bool) {
    if has_accent(w) {
        return;
    }
    let flags = ending.flags;
    let contracted = flags.has(flag::CONTRACTED);
    let optional = flags.has(flag::ACCENT_OPTIONAL);
    if is_long(w, ULTIMA, true, is_oblique) || (syllables(w) == 1 && contracted) {
        if syllable(w, PENULT).is_some() {
            accent_syllable(w, ACUTE, PENULT);
        } else if !optional {
            let circumflex = takes_final_circumflex(ending, form);
            accent_syllable(w, if circumflex { CIRCUMFLEX } else { ACUTE }, ULTIMA);
        }
    } else if syllable(w, ANTEPENULT).is_some() {
        accent_syllable(w, ACUTE, ANTEPENULT);
    } else if !optional {
        accent_last_two(w, flags, is_oblique && !contracted);
    }
}

/// Is this a genitive or dative of a third-declension noun with a
/// one-syllable stem, which is accented on the ending?
fn accents_ending(stem: &Piece, ending: &Info, end_text: &[u8], form: Form) -> bool {
    stem.is_nominal()
        && stem.stemtype & stemtype::DECL3 != 0
        && syllables(&stem.text) + syllables(end_text) == 2
        && !stem.has(flag::CONTRACTED)
        && !ending.has(flag::CONTRACTED)
        && !(joins_vowels(&stem.text, end_text) && form.number != DUAL)
        && form.case & (GENITIVE | DATIVE) != 0
}

/// Do stem and ending meet in two vowels, with another syllable before them?
fn joins_vowels(stem: &[u8], ending: &[u8]) -> bool {
    let mut w = Word::from(stem);
    w.cat(ending);
    match syllable(&w, ULTIMA) {
        Some(p) if p > 0 && is_vowel(w[p - 1]) => syllables(&w[..p - 1]) != 0,
        _ => false,
    }
}

/// Join a stem and an ending and accent the result where the stem calls for
/// it. `ending` describes the ending, `form` and `flags` the word. The ending
/// text itself is accented if that is where the accent falls. `is_ending` is
/// false if the stem is empty and the "ending" a complete word.
pub fn join_accented(
    ending: &Info,
    flags: Flags,
    stem: &Piece,
    end_text: &mut Word,
    form: Form,
    is_ending: bool,
    lang: Lang,
) -> Word {
    let mut word = join_persistent(ending, flags, stem, end_text, form, is_ending, lang);
    strip_zero_ending(&mut word);
    word
}

fn join_persistent(
    ending: &Info,
    flags: Flags,
    stem: &Piece,
    end_text: &mut Word,
    form: Form,
    is_ending: bool,
    lang: Lang,
) -> Word {
    let joined = |stem: &Word, end_text: &Word| {
        let mut w = *stem;
        w.cat_word(end_text);
        w
    };
    let stem_syllables = syllables(&stem.text);
    let end_syllables = syllables(end_text);
    if !lang.is_greek() || (stem_syllables == 0 && end_syllables == 0) {
        return joined(&stem.text, end_text);
    }
    if flags.has(flag::PROCLITIC) {
        return stem.text;
    }
    let is_oblique = matches!(form.case, GENITIVE | DATIVE);
    let optional = flags.has(flag::ACCENT_OPTIONAL);
    let enclitic = flags.has(flag::ENCLITIC);
    if has_accent(end_text) || has_accent(&stem.text) || (optional && enclitic) {
        return joined(&stem.text, end_text);
    }

    let on_ending =
        !(is_ending && stem.text.is_empty()) && accents_ending(stem, ending, end_text, form);
    if on_ending && end_syllables == 2 {
        if !optional {
            if let Some(p) = syllable_start(end_text, ULTIMA) {
                end_text.edit_tail(p, |t| accent_nominal(t, ending, form, is_oblique));
            }
        }
        return joined(&stem.text, end_text);
    }
    if on_ending || stem.has(flag::SUFF_ACC) || stem_syllables == 0 {
        if end_syllables >= 1 {
            accent_nominal(end_text, ending, form, is_oblique);
            return joined(&stem.text, end_text);
        }
        let mut word = joined(&stem.text, end_text);
        return match syllable_start(&word, ULTIMA) {
            Some(p) => {
                word.edit_tail(p, |t| accent_nominal(t, ending, form, is_oblique));
                word
            }
            None => Word::new(),
        };
    }

    let mut accented = stem.text;
    if has_fixed_penult(stem, form) || ending.has(flag::STEM_ACC) || stem_syllables == 1 {
        let long = |w: &Word, is_ending| natural_quantity(w, ULTIMA, is_ending, is_oblique);
        let stem_long = long(&stem.text, false) == Some(Quantity::Long);
        let end_quantity = long(end_text, true);
        let accent = if end_syllables == 1
            && stem_long
            && end_quantity == Some(Quantity::Short)
            && !enclitic
        {
            if optional {
                return joined(&stem.text, end_text);
            }
            CIRCUMFLEX
        } else if end_quantity == Some(Quantity::Long) || end_syllables == 2 {
            ACUTE
        } else if stem_long && stem.has(flag::CONTRACTED) {
            CIRCUMFLEX
        } else {
            ACUTE
        };
        accent_syllable(&mut accented, accent, ULTIMA);
        return joined(&accented, end_text);
    }
    if stem.has(flag::ANT_ACC) {
        if end_syllables == 0
            && is_long(&accented, PENULT, false, is_oblique)
            && quantity(&accented, ULTIMA, false, is_oblique) == Some(Quantity::Short)
            && !enclitic
        {
            accent_syllable(&mut accented, CIRCUMFLEX, PENULT);
        } else if end_syllables > 1 || is_long(end_text, ULTIMA, true, is_oblique) {
            accent_syllable(&mut accented, ACUTE, ULTIMA);
        } else {
            accent_syllable(&mut accented, ACUTE, PENULT);
        }
        return joined(&accented, end_text);
    }
    let mut word = joined(&stem.text, end_text);
    accent_nominal(&mut word, ending, form, is_oblique);
    word
}
