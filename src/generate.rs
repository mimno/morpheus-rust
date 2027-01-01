//! Building complete, accented words from stems and endings.

use crate::accent::{accent_recessive, join_accented};
use crate::augment::{add_augment, ending_needs_augment};
use crate::consts::{flag::*, stemtype::*};
use crate::form::*;
use crate::greek::*;
use crate::keys::Target;
use crate::library::Library;
use crate::text::*;

/// A form must be a third-declension monosyllable, or could be the oblique
/// case of one, with the accent on its ending.
pub fn may_be_third_mono(stemtype: u32, stem: &[u8], ending: &[u8]) -> bool {
    stemtype & DECL3 != 0 && syllable(stem, PENULT).is_none() && syllable(ending, PENULT).is_none()
}

impl Library {
    /// All forms of a stem described by `keys` that have the ending, preverb
    /// and dialect of `word`.
    pub fn stem_forms(&self, word: &GkWord, keys: &[u8]) -> Vec<GkWord> {
        let mut w = *word;
        if !self
            .keys
            .scan(keys, &mut w, Target::Stem, None)
            .has_stemtype
        {
            return Vec::new();
        }
        if word.has(SYLL_AUGMENT) && !w.stem.has(SYLL_AUGMENT)
            || !word.preverb.text.is_empty() && word.preverb.text != w.preverb.text
            || and_dialect(w.dialect, w.stem.dialect).is_none()
        {
            return Vec::new();
        }
        w.info.derivtype = w.stem.derivtype;
        let endings = self.find_endings(
            Some(&w.ending.text),
            keys,
            Some(&w.stem.text),
            !w.preverb.text.is_empty(),
            w.dialect,
        );
        let Some(first) = endings.first() else {
            return Vec::new();
        };
        w.info.stemtype = first.stemtype;

        let mut forms = Vec::new();
        for ending in endings.iter().take_while(|e| !e.text.is_empty()) {
            let augmentable = ending_needs_augment(ending);
            let unaugmented =
                w.stem.has(UNAUGMENTED) || w.has(UNAUGMENTED) || ending.has(UNAUGMENTED);
            if (w.preverb.has(PREVB_AUGMENT) || unaugmented) && !augmentable {
                continue;
            }
            let mood = w.stem.form.mood;
            if mood != 0 && mood != ending.form.mood {
                continue;
            }
            let mut ending = *ending;
            ending.stemtype = w.stemtype;
            let mut whole = w;
            whole.ending.text = ending.text;
            whole.form = ending.form;
            forms.extend(self.build(&whole, &mut ending));
        }
        forms
    }

    /// The forms of an irregular word, which is spelled out in full but for
    /// its preverb and accent. Flags found in `keys` are added to `word`.
    pub fn irregular_forms(
        &self,
        word: &mut GkWord,
        keys: &[u8],
        indeclinable: bool,
    ) -> Vec<GkWord> {
        let mut ending = Piece::default();
        let found = self
            .keys
            .scan(keys, word, Target::Separate(&mut ending.info), None);
        if !found.has_stemtype {
            return Vec::new();
        }
        word.stem.flags.add_all(ending.flags);
        if indeclinable {
            word.flags.add(INDECLFORM);
            ending.flags.add(INDECLFORM);
        }
        word.flags.add(IRREGFORM);
        ending.flags.add(IRREGFORM);
        word.ending.text.clear();
        word.info.stemtype = ending.stemtype;
        let Some(dialect) = and_dialect(ending.dialect, word.dialect) else {
            return Vec::new();
        };
        if ending.dialect != 0 {
            ending.dialect = dialect;
        }
        word.form = ending.form;
        if word.stem.has(UNAUGMENTED) && !ending_needs_augment(&ending) {
            return Vec::new();
        }
        let forms = self.build(word, &mut ending);
        word.stem.flags = Flags::default();
        word.flags.remove(INDECLFORM);
        forms
    }

    /// Join the stem of `word` to `ending`.
    fn build(&self, word: &GkWord, ending: &mut Piece) -> Vec<GkWord> {
        let mut form = *word;
        form.ending = *ending;
        form.stem.flags.add_all(word.flags);
        if and_dialect(ending.dialect, word.dialect).is_none() {
            Vec::new()
        } else if word.is_verbal() {
            self.build_verb(word, ending, form)
        } else {
            vec![self.build_noun(word, ending, form)]
        }
    }

    fn build_noun(&self, word: &GkWord, ending: &mut Piece, mut form: GkWord) -> GkWord {
        form.ending = *ending;
        let declined = word.is_nominal() || word.is_adjectival();
        ending.text = if declined || matches!(ending.form.mood, PARTICIPLE | INFINITIVE) {
            let mut text = ending.text;
            join_accented(
                &ending.info,
                ending.flags,
                &form.stem,
                &mut text,
                ending.form,
                true,
                self.lang,
            )
        } else {
            word.stem.text
        };
        if word.stem.has(ENCLITIC) {
            strip_alternate(&mut ending.text, ACUTE);
        }
        form.work_word = ending.text;
        form
    }

    /// Accent a finite verb.
    fn accent(&self, form: &mut GkWord, flags: Flags) {
        if self.lang.is_greek() {
            let inflection = form.form;
            accent_recessive(&mut form.work_word, &form.ending.info, inflection, flags);
        }
    }

    fn attach_preverb(&self, form: &mut GkWord, preverb: &[u8]) {
        let flags = &mut form.preverb.info.flags;
        self.preverbs().attach(&mut form.work_word, preverb, flags);
    }

    fn build_verb(&self, word: &GkWord, ending: &mut Piece, mut form: GkWord) -> Vec<GkWord> {
        form.ending = *ending;
        let mut preverb = Word::new();
        if word.stem.has(HAS_PREVERB) {
            preverb = word.preverb.text;
            strip_accents(&mut preverb);
        }
        if matches!(form.form.mood, PARTICIPLE | INFINITIVE) {
            form.stem.flags.remove(SYLL_AUGMENT);
            let mut form = self.build_noun(word, ending, form);
            if !preverb.is_empty() {
                self.attach_preverb(&mut form, &preverb);
            }
            return vec![form];
        }

        form.work_word = word.stem.text;
        let irregular = ending.text.is_empty();
        if !irregular {
            if ending.text[0] != STAR {
                form.work_word.cat_word(b"-");
                form.work_word.cat_word(&ending.text);
            }
            if form.stem.has(ENCLITIC) {
                return vec![form];
            }
            let flags = form.stem.flags;
            let mut forms = add_augment(&mut form, flags, self.lang);
            let past = matches!(form.form.tense, PLUPERF | FUTPERF | PERFECT);
            if forms.is_empty() && is_vowel(form.work_word.at(0)) && past {
                forms.push(form);
            }
            if !forms.is_empty() {
                self.finish_augmented(&mut forms, &preverb);
                return forms;
            }
        }

        let monosyllable = syllables(&form.work_word) == 1 && !preverb.is_empty();
        if irregular {
            form.stem.info.flags.add_all(ending.flags);
            form.ending.flags = Flags::default();
            form.flags = Flags::default();
            if monosyllable {
                self.join_monosyllable(&mut form, ending.form, &preverb);
                strip_hyphens(&mut form.work_word);
            } else if !preverb.is_empty() {
                if form.preverb.has(PREVB_AUGMENT) {
                    form.stem.flags.add(PREVB_AUGMENT);
                }
                let flags = &mut form.stem.info.flags;
                self.preverbs().attach(&mut form.work_word, &preverb, flags);
                form.stem.flags.remove(PREVB_AUGMENT);
            }
            if form.stem.has(ENCLITIC) && preverb.is_empty() {
                strip_accents(&mut form.work_word);
            } else {
                if form.stem.has(NO_CIRCUMFLEX) {
                    form.ending.flags.add(NO_CIRCUMFLEX);
                }
                let flags = form.stem.flags;
                self.accent(&mut form, flags);
            }
        } else if monosyllable {
            let inflection = form.form;
            self.join_monosyllable(&mut form, inflection, &preverb);
        } else {
            if !preverb.is_empty() {
                self.attach_preverb(&mut form, &preverb);
            }
            let flags = form.stem.flags;
            self.accent(&mut form, flags);
        }
        strip_hyphens(&mut form.work_word);
        vec![form]
    }

    fn finish_augmented(&self, forms: &mut [GkWord], preverb: &[u8]) {
        for i in 0..forms.len() {
            let form = &mut forms[i];
            let flags = form.ending.flags;
            if form.preverb.has(PREVB_AUGMENT) {
                self.attach_preverb(form, preverb);
                self.accent(form, form.ending.flags);
                strip_hyphens(&mut form.work_word);
            } else {
                self.accent(form, flags);
                // Only the first form loses its hyphen here. In the others it
                // stays, and shows in the output.
                strip_hyphens(&mut forms[0].work_word);
                if !preverb.is_empty() {
                    self.attach_preverb(&mut forms[i], preverb);
                }
            }
        }
    }

    /// Monosyllabic verb forms keep the accent, except in some imperatives of
    /// the aorist middle.
    fn join_monosyllable(&self, form: &mut GkWord, inflection: Form, preverb: &[u8]) {
        if inflection.mood == IMPERATIVE
            && inflection.tense == AORIST
            && inflection.voice & MIDDLE != 0
            && (syllables(preverb) == 1 || is_vowel(form.work_word.at(0)))
        {
            self.accent(form, form.ending.flags);
            self.attach_preverb(form, preverb);
        } else {
            self.attach_preverb(form, preverb);
            form.ending.flags.add(STEM_ACC);
            self.accent(form, form.ending.flags);
        }
    }
}
