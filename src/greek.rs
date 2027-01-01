//! Letters, syllables, quantity and diacritics of beta-code words.

use crate::text::{Peek, Word};

pub const ACUTE: u8 = b'/';
pub const GRAVE: u8 = b'\\';
pub const CIRCUMFLEX: u8 = b'=';
pub const DIAERESIS: u8 = b'+';
pub const SUBSCRIPT: u8 = b'|';
pub const LONG_MARK: u8 = b'_';
pub const SHORT_MARK: u8 = b'^';
pub const ROUGH: u8 = b'(';
pub const SMOOTH: u8 = b')';
/// Marks a capital, and as a whole ending stands for "no ending".
pub const STAR: u8 = b'*';

/// Syllables are counted from the end of the word.
pub const ULTIMA: usize = 0;
pub const PENULT: usize = 1;
pub const ANTEPENULT: usize = 2;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    Greek,
    Latin,
    Italian,
}

impl Lang {
    pub fn is_greek(self) -> bool {
        self == Lang::Greek
    }
}

fn is_letter(c: u8) -> bool {
    c.is_ascii_alphabetic() && !matches!(c, b'j' | b'v' | b'J' | b'V')
}
pub fn is_short_vowel(c: u8) -> bool {
    matches!(c.to_ascii_lowercase(), b'a' | b'e' | b'i' | b'o' | b'u')
}
pub fn is_long_vowel(c: u8) -> bool {
    matches!(c, b'h' | b'w' | b'H' | b'W')
}
pub fn is_vowel(c: u8) -> bool {
    is_short_vowel(c) || is_long_vowel(c)
}
pub fn is_cons(c: u8) -> bool {
    is_letter(c) && !is_vowel(c)
}
pub fn is_accent(c: u8) -> bool {
    matches!(c, ACUTE | GRAVE | CIRCUMFLEX)
}
pub fn is_breath(c: u8) -> bool {
    matches!(c, ROUGH | SMOOTH)
}
pub fn is_quant(c: u8) -> bool {
    matches!(c, LONG_MARK | SHORT_MARK)
}
pub fn is_labial(c: u8) -> bool {
    matches!(c, b'p' | b'b' | b'f')
}
pub fn is_dental(c: u8) -> bool {
    matches!(c, b't' | b'd' | b'q')
}
pub fn is_palatal(c: u8) -> bool {
    matches!(c, b'k' | b'g' | b'x' | b'c')
}
pub fn is_aspirate(c: u8) -> bool {
    matches!(c, b'f' | b'q' | b'x')
}
pub fn is_unaspirated(c: u8) -> bool {
    matches!(c, b'p' | b't' | b'k' | b'b' | b'd' | b'g')
}
pub fn is_stop(c: u8) -> bool {
    is_unaspirated(c) || is_aspirate(c)
}
pub fn is_liquid(c: u8) -> bool {
    matches!(c, b'l' | b'r')
}
pub fn is_nasal(c: u8) -> bool {
    matches!(c, b'm' | b'n')
}

// ---- syllables ----------------------------------------------------------

/// Is the letter at `p` the second half of a diphthong?
pub fn is_diphthong(w: &[u8], p: usize) -> bool {
    if p == 0 || w.at(p + 1) == DIAERESIS {
        return false;
    }
    let second = w.at(p).to_ascii_lowercase();
    let first = w.at(p - 1).to_ascii_lowercase();
    match first {
        b'a' | b'e' | b'o' => matches!(second, b'i' | b'u'),
        b'u' => second == b'i',
        b'h' => second == b'u',
        _ => false,
    }
}

pub fn syllables(w: &[u8]) -> usize {
    (0..w.len())
        .filter(|&i| is_vowel(w[i]) && !is_diphthong(w, i))
        .count()
}

/// Position of the (last) vowel of a syllable counted from the end.
pub fn syllable(w: &[u8], syll: usize) -> Option<usize> {
    let mut count = 0;
    for p in (0..w.len()).rev() {
        if is_vowel(w[p]) {
            if count == syll {
                return Some(p);
            }
            if !is_diphthong(w, p) {
                count += 1;
            }
        }
    }
    None
}

/// Like [`syllable`], but the first vowel of a diphthong, and the start of a
/// word that has no syllables at all.
pub fn syllable_start(w: &[u8], syll: usize) -> Option<usize> {
    if syllables(w) == 0 {
        return Some(0);
    }
    syllable(w, syll).map(|p| if is_diphthong(w, p) { p - 1 } else { p })
}

/// Where the accent of a syllable is, or would be.
pub fn accent_position(w: &[u8], syll: usize) -> Option<usize> {
    let mut p = syllable(w, syll)? + 1;
    while is_breath(w.at(p)) || is_quant(w.at(p)) {
        p += 1;
    }
    Some(p)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Quantity {
    Long,
    Short,
}

pub fn quantity(w: &[u8], syll: usize, is_ending: bool, is_oblique: bool) -> Option<Quantity> {
    match w.at(syllable(w, syll)? + 1) {
        LONG_MARK => Some(Quantity::Long),
        SHORT_MARK => Some(Quantity::Short),
        _ => natural_quantity(w, syll, is_ending, is_oblique),
    }
}

pub fn natural_quantity(
    w: &[u8],
    syll: usize,
    is_ending: bool,
    is_oblique: bool,
) -> Option<Quantity> {
    use Quantity::*;
    let p = syllable(w, syll)?;
    for &c in w[p..].iter().take_while(|&&c| !is_cons(c)) {
        match c {
            LONG_MARK => return Some(Long),
            SHORT_MARK => return Some(Short),
            _ => {}
        }
    }
    let next = w.at(p + 1);
    if next == SUBSCRIPT || (is_breath(next) && w.at(p + 2) == SUBSCRIPT) {
        return Some(Long);
    }
    if is_diphthong(w, p) {
        // Final -ai and -oi count as short.
        let last = next == 0 || (is_accent(next) && w.at(p + 2) == 0);
        let short =
            w[p] == b'i' && matches!(w[p - 1], b'a' | b'o') && is_ending && !is_oblique && last;
        return Some(if short { Short } else { Long });
    }
    Some(if is_long_vowel(w[p]) { Long } else { Short })
}

/// Is the vowel at the start of `s` followed by a double consonant or two?
pub fn long_by_position(s: &[u8]) -> bool {
    let n = s
        .iter()
        .take_while(|&&c| is_vowel(c) || !c.is_ascii_alphabetic())
        .count();
    let (a, b) = (s.at(n), s.at(n + 1));
    matches!(a, b'c' | b'y' | b'z') || (is_cons(a) && is_cons(b))
}

// ---- queries ------------------------------------------------------------

pub fn has_accent(w: &[u8]) -> bool {
    w.iter().any(|&c| is_accent(c))
}
pub fn accent_count(w: &[u8]) -> usize {
    w.iter().filter(|&&c| is_accent(c)).count()
}
pub fn has_diaeresis(w: &[u8]) -> bool {
    w.contains(&DIAERESIS)
}
pub fn has_quantity(w: &[u8]) -> bool {
    w.iter().any(|&c| is_quant(c))
}
/// The first breathing mark in the word.
pub fn breathing(w: &[u8]) -> Option<u8> {
    w.iter().copied().find(|&c| is_breath(c))
}

/// Does the next consonant group after the one at the start of `s` begin with
/// an aspirate?
pub fn next_cons_rough(s: &[u8]) -> bool {
    let a = s
        .iter()
        .take_while(|&&c| is_cons(c) || is_accent(c))
        .count();
    let b = s[a..]
        .iter()
        .take_while(|&&c| is_vowel(c) || is_accent(c))
        .count();
    let c = s.at(a + b);
    is_aspirate(c) || (c == b's' && is_aspirate(s.at(a + b + 1)))
}

/// Does `w` end in `ending`, ignoring accents and diaereses?
pub fn ends_in(w: &[u8], ending: &[u8]) -> bool {
    let plain = |s: &[u8]| {
        let mut s = Word::from(s);
        s.retain(|c| !is_accent(c) && c != DIAERESIS);
        s
    };
    plain(w).ends_with(&plain(ending))
}

// ---- edits --------------------------------------------------------------

/// Put an accent on the vowel at `p`.
pub fn add_accent(w: &mut Word, accent: u8, p: usize) {
    if w.at(0) == STAR && is_breath(w.at(1)) && (p == 2 || (p == 3 && is_diphthong(w, p))) {
        w.insert(2, accent);
        return;
    }
    let mut p = p + 1;
    while is_breath(w.at(p)) || is_quant(w.at(p)) {
        p += 1;
    }
    if accent == CIRCUMFLEX && w.at(p - 1) == LONG_MARK {
        w.remove(p - 1);
        p -= 1;
    }
    w.insert(p, accent);
}

/// Put a breathing on the vowel or diphthong at `at`.
pub fn add_breath_at(w: &mut Word, at: usize, breath: u8) {
    let (c, next) = (w.at(at), w.at(at + 1));
    let skip = match c {
        b'a' | b'e' | b'o' if w.at(at + 2) != DIAERESIS && matches!(next, b'i' | b'u') => 2,
        b'w' | b'h' if next == b'u' => 2,
        _ if is_vowel(c) => 1,
        _ => 0,
    };
    w.insert(at + skip, breath);
}

pub fn add_breath(w: &mut Word, breath: u8) {
    add_breath_at(w, 0, breath);
}

/// Remove all accents. Returns one more than the number of syllables from the
/// last accent to the end of the word, or 0 if there was none.
pub fn strip_accents(w: &mut Word) -> usize {
    let found = match w.iter().rposition(|&c| is_accent(c)) {
        Some(p) => syllables(&w[p..]) + 1,
        None => 0,
    };
    w.retain(|c| !is_accent(c));
    found
}

pub fn strip_quantity(w: &mut Word) {
    w.retain(|c| !is_quant(c));
}
pub fn strip_short_marks(w: &mut Word) {
    w.retain(|c| c != SHORT_MARK);
}
pub fn strip_breath(w: &mut Word) {
    w.retain(|c| !is_breath(c));
}
pub fn strip_diaeresis(w: &mut Word) {
    w.retain(|c| c != DIAERESIS);
}
/// Remove the hyphens that separate stem from ending.
pub fn strip_hyphens(w: &mut Word) {
    w.retain(|c| c != b'-');
}

/// Remove a character wherever it occurs, except directly after another
/// occurrence that was just removed.
pub fn strip_alternate(w: &mut Word, c: u8) {
    let mut i = 0;
    while i < w.len() {
        if w[i] == c {
            w.remove(i);
        }
        i += 1;
    }
}

pub fn strip_zero_ending(w: &mut Word) {
    if w.from_end(1) == STAR {
        w.pop();
    }
}

pub fn strip_meta(w: &mut Word) {
    strip_quantity(w);
    strip_zero_ending(w);
    strip_hyphens(w);
    strip_rr_breaths(w);
}

/// Write medial `r)r(` as plain `rr`.
pub fn strip_rr_breaths(w: &mut Word) {
    let mut i = 1;
    while i < w.len() {
        if w[i..].starts_with(b"r)r(") {
            w.remove(i + 3);
            w.remove(i + 1);
        }
        i += 1;
    }
}

/// Keep only the first accent.
pub fn strip_extra_accents(w: &mut Word) {
    if let Some(p) = w.iter().position(|&c| is_accent(c)) {
        w.edit_tail(p + 1, |t| t.retain(|c| !is_accent(c)));
    }
}

/// Keep a breathing only if no consonant or other breathing precedes it.
pub fn strip_extra_breaths(w: &mut Word) {
    let mut i = if w.starts_with(b"r(") { 2 } else { 0 };
    let mut extra = false;
    while i < w.len() {
        if is_cons(w[i]) {
            extra = true;
        } else if is_breath(w[i]) {
            if extra {
                w.remove(i);
            }
            extra = true;
        }
        i += 1;
    }
}

/// Drop the capital marker: `*)aqhna` becomes `a)qhna`.
pub fn lowercase(w: &mut Word) {
    if w.at(0) != STAR {
        return;
    }
    match w.iter().position(|c| c.is_ascii_alphabetic()) {
        Some(p) => {
            w[0] = w[p];
            w.remove(p);
        }
        None => w.clear(),
    }
}

/// Dissimilate the first of two successive aspirates (Grassmann's law).
pub fn dissimilate(w: &mut Word) -> bool {
    for i in 0..w.len() {
        if is_aspirate(w[i]) && next_cons_rough(&w[i..]) {
            w[i] = match w[i] {
                b'q' => b't',
                b'x' => b'k',
                _ => b'p',
            };
            return true;
        }
    }
    false
}

/// The aspirated counterpart of an unaspirated stop.
pub fn aspirated(c: u8) -> u8 {
    match c {
        b't' | b'd' => b'q',
        b'p' | b'b' => b'f',
        b'k' | b'g' => b'x',
        _ => c,
    }
}

/// Clean up a word from running text: drop punctuation, diaereses and capital
/// markers inside the word, turn grave accents into acutes and keep only the
/// first accent.
pub fn standardize(w: &mut Word) {
    let junk = |c: u8| {
        matches!(
            c,
            b',' | b'.' | b':' | b';' | b'"' | b'<' | b'>' | b'[' | b']' | b'^' | b'-'
        )
    };
    strip_diaeresis(w);
    strip_rr_breaths(w);
    let start = w.iter().take_while(|&&c| junk(c)).count();
    let mut out = Word::new();
    let mut accented = false;
    for (i, &c) in w.iter().enumerate().skip(start) {
        if is_accent(c) {
            if !accented {
                out.push(if c == GRAVE { ACUTE } else { c });
            }
            accented = true;
        } else if !junk(c) && !(c == STAR && i > 0) {
            out.push(c);
        }
    }
    *w = out;
}

// ---- comparison ---------------------------------------------------------

/// Iota subscript sorts as iota.
fn fold(c: u8) -> i32 {
    (if c == SUBSCRIPT { b'i' } else { c }) as i32
}

pub fn compare(a: &[u8], b: &[u8]) -> i32 {
    for i in 0.. {
        let (x, y) = (a.at(i), b.at(i));
        if fold(x) != fold(y) {
            return fold(x) - fold(y);
        }
        if x == 0 {
            break;
        }
    }
    0
}

/// Compare at most `n` bytes.
pub fn compare_prefix(a: &[u8], b: &[u8], n: usize) -> i32 {
    compare(&a[..a.len().min(n)], &b[..b.len().min(n)])
}

/// Compare letters, iota subscripts and long marks only.
pub fn compare_letters(a: &[u8], b: &[u8]) -> i32 {
    let counts = |c: &&u8| c.is_ascii_alphabetic() || **c == SUBSCRIPT || **c == LONG_MARK;
    let (mut a, mut b) = (a.iter().filter(counts), b.iter().filter(counts));
    loop {
        let (x, y) = (
            a.next().copied().unwrap_or(0),
            b.next().copied().unwrap_or(0),
        );
        if fold(x) != fold(y) {
            return fold(x) - fold(y);
        }
        if x == 0 {
            return 0;
        }
    }
}

/// C `strcmp`.
pub fn compare_bytes(a: &[u8], b: &[u8]) -> i32 {
    a.cmp(b) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edit(s: &[u8], f: impl FnOnce(&mut Word)) -> String {
        let mut w = Word::from(s);
        f(&mut w);
        String::from_utf8(w.to_vec()).unwrap()
    }

    #[test]
    fn syllable_counts() {
        assert_eq!(syllables(b"a)/nqrwpos"), 3);
        assert_eq!(syllables(b"oi)=kos"), 2);
        assert_eq!(syllables(b"Daui+d"), 2);
        assert_eq!(syllables(b""), 0);
    }

    #[test]
    fn accents() {
        assert_eq!(edit(b"oi)kos", |w| add_accent(w, CIRCUMFLEX, 1)), "oi)=kos");
        assert_eq!(edit(b"*)aqhna", |w| add_accent(w, ACUTE, 2)), "*)/aqhna");
        assert_eq!(edit(b"nu_n", |w| add_accent(w, CIRCUMFLEX, 1)), "nu=n");
        let mut w = Word::from(b"a)/nqrwpos");
        assert_eq!(strip_accents(&mut w), 3);
        assert_eq!(&w[..], b"a)nqrwpos");
    }

    #[test]
    fn breathings() {
        assert_eq!(edit(b"oikos", |w| add_breath(w, SMOOTH)), "oi)kos");
        assert_eq!(edit(b"o+ikos", |w| add_breath(w, SMOOTH)), "o)+ikos");
        assert_eq!(edit(b"pro)e)xw", strip_extra_breaths), "proexw");
    }

    #[test]
    fn final_ai_is_short_except_in_oblique_cases() {
        assert!(quantity(b"xwrai", ULTIMA, true, false) == Some(Quantity::Short));
        assert!(quantity(b"xwrai", ULTIMA, true, true) == Some(Quantity::Long));
        assert!(quantity(b"xwra|", ULTIMA, true, false) == Some(Quantity::Long));
    }

    #[test]
    fn text_cleanup() {
        assert_eq!(edit(b"kai\\,", standardize), "kai/");
        assert_eq!(edit(b"a)/nqrwpo/s", standardize), "a)/nqrwpos");
        assert_eq!(edit(b"*)aqh/nh.", standardize), "*)aqh/nh");
    }

    #[test]
    fn grassmann() {
        assert_eq!(edit(b"qeqhka", |w| assert!(dissimilate(w))), "teqhka");
    }
}
