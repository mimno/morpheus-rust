//! Augment and reduplication of Greek verbs.

use crate::consts::{dialect::*, flag};
use crate::form::*;
use crate::greek::*;
use crate::text::*;

struct Augment {
    plain: &'static [u8],
    augmented: &'static [u8],
    dialect: i16,
    /// Do not look for further matches after this one.
    only: bool,
}

const fn aug(plain: &'static [u8], augmented: &'static [u8], dialect: i16, only: bool) -> Augment {
    Augment {
        plain,
        augmented,
        dialect,
        only,
    }
}

const TEMPORAL: &[Augment] = &[
    aug(b"ai)", b"h)|", ALL_DIAL, false),
    aug(b"ai(", b"h(|", ALL_DIAL, false),
    aug(b"ei)", b"h)|", ALL_DIAL, false),
    aug(b"ei(", b"h(|", ALL_DIAL, false),
    aug(b"oi)", b"w)|", ALL_DIAL, false),
    aug(b"oi(", b"w(|", ALL_DIAL, false),
    aug(b"oi)", b"w)|", ALL_DIAL, false),
    aug(b"oi(", b"w(|", ALL_DIAL, false),
    aug(b"au)", b"hu)", ALL_DIAL, false),
    aug(b"au(", b"hu(", ALL_DIAL, false),
    aug(b"au)", b"au)", DORIC, false),
    aug(b"au(", b"au(", DORIC, false),
    aug(b"eu)", b"hu)", ALL_DIAL, false),
    aug(b"eu(", b"hu(", ALL_DIAL, false),
    aug(b"e)e", b"e)e", EPIC, true),
    aug(b"e(e", b"e(e", EPIC, true),
    aug(b"a)", b"h)", ATTIC | IONIC | EPIC, false),
    aug(b"a(", b"h(", ATTIC | IONIC | EPIC, false),
    aug(b"a)", b"a_)", DORIC | AEOLIC, false),
    aug(b"a(", b"a_(", DORIC | AEOLIC, false),
    aug(b"e)", b"h)", ALL_DIAL, false),
    aug(b"e(", b"h(", ALL_DIAL, false),
    aug(b"h(", b"h(", ALL_DIAL, false),
    aug(b"h)", b"h)", ALL_DIAL, false),
    aug(b"i(", b"i_(", ALL_DIAL, false),
    aug(b"i)", b"i_)", ALL_DIAL, false),
    aug(b"o)", b"w)", ALL_DIAL, false),
    aug(b"o(", b"w(", ALL_DIAL, false),
    aug(b"w)", b"w)", ALL_DIAL, false),
    aug(b"w(", b"w(", ALL_DIAL, false),
    aug(b"u)", b"u_)", ALL_DIAL, false),
    aug(b"u(", b"u_(", ALL_DIAL, false),
    aug(b"ou)", b"ou)", ALL_DIAL, false),
    aug(b"ou(", b"ou(", ALL_DIAL, false),
];

const SYLLABIC: &[Augment] = &[
    aug(b"i)", b"ei)", ALL_DIAL, false),
    aug(b"i(", b"ei(", ALL_DIAL, false),
    aug(b"i)", b"e)i", ALL_DIAL, false),
    aug(b"i(", b"e(i", ALL_DIAL, false),
    aug(b"oi)w", b"oi)w", ALL_DIAL, false),
    aug(b"e)oi", b"e)w|", ALL_DIAL, true),
    aug(b"e(oi", b"e(w|", ALL_DIAL, true),
    aug(b"oi)", b"e)w|", ALL_DIAL, false),
    aug(b"oi(", b"e(w|", ALL_DIAL, false),
    aug(b"ei(", b"ei(", ALL_DIAL, false),
    aug(b"ei)", b"ei)", ALL_DIAL, false),
    aug(b"e)", b"ei)", ALL_DIAL, false),
    aug(b"e(", b"ei(", ALL_DIAL, false),
    aug(b"a)", b"e)a", ALL_DIAL, false),
    aug(b"a(", b"e(a", ALL_DIAL, false),
    aug(b"h)", b"e)h", ALL_DIAL, false),
    aug(b"h(", b"e(h", ALL_DIAL, false),
    aug(b"w)", b"e)w", ALL_DIAL, false),
    aug(b"w(", b"e(w", ALL_DIAL, false),
    aug(b"o)", b"e)w", ALL_DIAL, false),
    aug(b"o(", b"e(w", ALL_DIAL, false),
    aug(b"e)", b"ei)", ALL_DIAL, false),
    aug(b"e(", b"ei(", ALL_DIAL, false),
    aug(b"eu)", b"eu)", ALL_DIAL, false),
    aug(b"eu(", b"eu(", ALL_DIAL, false),
    aug(b"ou)", b"e)ou", ALL_DIAL, false),
    aug(b"ou(", b"e(ou", ALL_DIAL, false),
];

/// All augmented versions of a form, or the form itself if it takes no
/// augment. The flag says whether it has an augment.
pub fn add_augment(form: &mut GkWord, flags: Flags, lang: Lang) -> Vec<GkWord> {
    if flags.has(flag::UNAUGMENTED) || form.ending.has(flag::UNAUGMENTED) {
        form.stem.flags.add(flag::UNAUGMENTED);
        return Vec::new();
    }
    if !lang.is_greek() {
        return Vec::new();
    }
    let syllabic = form.stem.has(flag::SYLL_AUGMENT);
    if !needs_augment(form, &form.work_word) {
        form.stem.flags.remove(flag::SYLL_AUGMENT);
        return if form.stem.has(flag::HAS_AUGMENT) {
            vec![*form]
        } else {
            Vec::new()
        };
    }
    let mut forms = augment(form, syllabic);
    match forms.first_mut() {
        Some(first) => first.stem.flags.add(flag::HAS_AUGMENT),
        None => form.stem.flags.add(flag::HAS_AUGMENT),
    }
    forms
}

/// Does a form in this tense and mood take an augment it does not yet have?
pub fn needs_augment(form: &GkWord, stem: &[u8]) -> bool {
    if form.stem.has(flag::HAS_AUGMENT) || form.form.mood != INDICATIVE {
        return false;
    }
    match form.form.tense {
        IMPERF | AORIST => true,
        PLUPERF => form.stem.has(flag::ATTIC_REDUPL) || !matches!(stem.at(0), b'e' | b'h'),
        _ => false,
    }
}

/// Like [`needs_augment`], for an ending on its own.
pub fn ending_needs_augment(ending: &Info) -> bool {
    let word = GkWord {
        info: *ending,
        stem: Piece {
            info: *ending,
            ..Default::default()
        },
        ..Default::default()
    };
    needs_augment(&word, b"")
}

fn augment(form: &GkWord, syllabic: bool) -> Vec<GkWord> {
    let c = form.work_word.at(0);
    if !is_cons(c) {
        return augment_vowel(form, syllabic);
    }
    let mut out = *form;
    let w = &mut out.work_word;
    if w.starts_with(b"r(") {
        if form.stem.has(flag::RAW_SONANT) {
            strip_breath(w);
        } else {
            w[1] = b'r';
        }
        out.augment.text = b"r(>e)rr".into();
    } else if form.stem.has(flag::SYLL_AUGMENT) {
        w.insert(0, c);
        out.augment.text = [c, b'>', b'e', b')', c, c][..].into();
    }
    w.insert(0, SMOOTH);
    w.insert(0, b'e');
    if out.augment.text.is_empty() {
        out.augment.text = b"e)".into();
    }
    vec![out]
}

fn augment_vowel(form: &GkWord, syllabic: bool) -> Vec<GkWord> {
    let mut word = form.work_word;
    strip_alternate(&mut word, b'-');
    let mut out = Vec::new();
    for a in if syllabic { SYLLABIC } else { TEMPORAL } {
        let Some(rest) = word.strip_prefix(a.plain) else {
            continue;
        };
        let Some(dialect) = and_dialect(form.dialect, a.dialect) else {
            continue;
        };
        let mut new = *form;
        if dialect != 0 {
            new.dialect = dialect;
        }
        new.work_word = a.augmented.into();
        new.work_word
            .cat_word(rest.strip_prefix(b"^").unwrap_or(rest));
        new.augment.text = a.plain.into();
        new.augment.text.push(b'>');
        new.augment.text.cat(a.augmented);
        new.augment.dialect = a.dialect;
        if syllabic {
            new.augment.flags.add(flag::SYLL_AUGMENT);
            new.stem.flags.remove(flag::SYLL_AUGMENT);
        }
        out.push(new);
        if a.only {
            break;
        }
    }
    out
}

/// Add the first temporal augment that fits.
pub fn augment_simply(w: &mut Word) {
    let form = GkWord {
        work_word: *w,
        ..Default::default()
    };
    if let Some(f) = augment(&form, false).first() {
        *w = f.work_word;
    }
}

/// Reduplicate a stem with the vowel `vowel` (`e` in the perfect, `i` in the
/// present). Stems that cannot be reduplicated are augmented instead.
pub fn reduplicate(w: &mut Word, syllabic: bool, vowel: u8) {
    let form = GkWord {
        work_word: *w,
        ..Default::default()
    };
    if let Some(f) = reduplicate_form(&form, syllabic, vowel).first() {
        *w = f.work_word;
    }
}

pub fn reduplicate_form(form: &GkWord, syllabic: bool, vowel: u8) -> Vec<GkWord> {
    let w = &form.work_word;
    let (c, next) = (w.at(0), w.at(1));
    let cluster = is_cons(c) && is_cons(next) && !is_liquid(next);
    if (vowel != b'i' && (cluster || w.starts_with(b"gn") || w.starts_with(b"gl")))
        || matches!(c, b'z' | b'c' | b'y' | b'r')
        || is_vowel(c)
    {
        return augment(form, syllabic);
    }
    let mut out = *form;
    out.work_word.insert(0, vowel);
    out.work_word.insert(
        0,
        match c {
            b'q' => b't',
            b'x' => b'k',
            b'f' => b'p',
            _ => c,
        },
    );
    vec![out]
}

/// The stem without its reduplication, if it has one.
pub fn strip_reduplication(w: &Word, vowel: u8) -> Option<Word> {
    let mut bare = *w;
    strip_accents(&mut bare);
    let c = match bare.at(2) {
        b'q' => b't',
        b'x' => b'k',
        b'f' => b'p',
        c => c,
    };
    (bare.at(1) == vowel && bare.at(0) == c).then(|| w[2.min(w.len())..].into())
}

/// Possible unaugmented stems of `s`, each with its description and, if the
/// augment hides a vowel quantity, the augmented stem spelled with it.
pub fn strip_augment(
    s: &[u8],
    max: usize,
    syllabic: bool,
    reduplicated: bool,
) -> Vec<(Piece, Word)> {
    let mood = if reduplicated { 0 } else { INDICATIVE };
    let piece = |parts: [&[u8]; 2], mood: u8| {
        let mut p = Piece::default();
        p.text.cat_word(parts[0]);
        p.text.cat_word(parts[1]);
        p.form.mood = mood;
        p
    };
    if let Some(rest) = s.strip_prefix(b"e)rr") {
        return vec![(piece([b"r(", rest], mood), Word::new())];
    }
    if let Some(rest) = s.strip_prefix(b"e)r") {
        let mut p = piece([b"r(", rest], mood);
        p.flags.add(flag::RAW_SONANT);
        return vec![(p, Word::new())];
    }
    if let Some(rest) = s.strip_prefix(b"e)").filter(|r| is_cons(r.at(0))) {
        let mut out = vec![(piece([rest, b""], mood), Word::new())];
        if rest.at(0) == rest.at(1) {
            let mut p = piece([&rest[1..], b""], 0);
            p.flags.add(flag::SYLL_AUGMENT);
            out.push((p, Word::new()));
        }
        return out;
    }
    let mut out = Vec::new();
    let tables = [(TEMPORAL, false), (SYLLABIC, true)];
    for (table, is_syllabic) in tables.into_iter().take(if syllabic { 2 } else { 1 }) {
        for a in table {
            if out.len() >= max {
                break;
            }
            let mut bare = Word::from(a.augmented);
            strip_quantity(&mut bare);
            if compare_prefix(&bare, s, bare.len()) != 0 {
                continue;
            }
            let rest = &s[bare.len()..];
            let mut p = piece([a.plain, rest], mood);
            let mut marked = Word::new();
            if is_syllabic {
                p.dialect = a.dialect;
                p.flags.add(flag::SYLL_AUGMENT);
            } else if bare[..] != *a.augmented {
                p.dialect = a.dialect;
                marked = a.augmented.into();
                marked.cat_word(rest);
            }
            out.push((p, marked));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(s: &[u8], f: impl Fn(&mut Word)) -> String {
        let mut w = Word::from(s);
        f(&mut w);
        String::from_utf8(w.to_vec()).unwrap()
    }

    #[test]
    fn augments() {
        assert_eq!(text(b"lu", augment_simply), "e)lu");
        assert_eq!(text(b"a)kou", augment_simply), "h)kou");
        assert_eq!(text(b"r(ip", augment_simply), "e)rrip");
    }

    #[test]
    fn reduplication() {
        assert_eq!(text(b"qu", |w| reduplicate(w, false, b'e')), "tequ");
        assert_eq!(text(b"zht", |w| reduplicate(w, false, b'e')), "e)zht");
        let bare = strip_reduplication(&b"teqnhk".into(), b'e').unwrap();
        assert_eq!(&bare[..], b"qnhk");
    }

    #[test]
    fn augment_removal() {
        let stems: Vec<_> = strip_augment(b"h)kou", 12, false, false)
            .iter()
            .map(|(p, _)| String::from_utf8(p.text.to_vec()).unwrap())
            .collect();
        assert_eq!(stems, ["a)kou", "e)kou", "h)kou"]);
    }
}
