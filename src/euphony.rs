//! Consonant changes where a verb stem meets its ending.

use crate::greek::*;
use crate::text::*;

/// Append `ending` to `stem`, adjusting the consonants that meet.
pub fn conjoin(stem: &mut Word, ending: &[u8]) {
    let mut end = Word::from(ending);
    let Some(p) = stem.len().checked_sub(1) else {
        stem.cat_word(&end);
        return;
    };
    let c = stem[p];
    if (is_dental(c) || matches!(c, b'z' | b'n')) && ending.starts_with(b"ss") {
        stem.set_tail(p, ending);
        return;
    }
    loop {
        // The rules look at the last letter, and after dropping it at the one
        // before, but never further back.
        let q = if stem.len() > p {
            p
        } else {
            p.saturating_sub(1)
        };
        let changed = match end.at(0) {
            b's' => before_sigma(stem, q, &mut end),
            b'q' => before_theta(stem, q),
            b'm' => before_mu(stem, q),
            b't' => before_tau(stem, q),
            _ => false,
        };
        if !changed {
            break;
        }
    }
    stem.cat_word(&end);
}

fn before_sigma(stem: &mut Word, q: usize, end: &mut Word) -> bool {
    if stem.at(q) == b'q' && end.starts_with(b"sk") {
        stem[q] = b's';
        end[1] = b'x';
    }
    let c = stem.at(q);
    if is_cons(c) && is_cons(end.at(1)) {
        end.remove(0);
    } else if is_labial(c) {
        stem[q] = b'y';
        end.remove(0);
    } else if is_palatal(c) {
        stem[q] = b'c';
        end.remove(0);
    } else if is_dental(c) || is_nasal(c) || matches!(c, b'z' | b's') {
        stem.truncate(q);
    } else {
        return false;
    }
    true
}

/// Replace the letter at `q`; false if it is already right.
fn become_letter(stem: &mut Word, q: usize, c: u8) -> bool {
    let changed = stem[q] != c;
    stem[q] = c;
    changed
}

fn before_theta(stem: &mut Word, q: usize) -> bool {
    match stem.at(q) {
        c if is_labial(c) => become_letter(stem, q, b'f'),
        c if is_palatal(c) => become_letter(stem, q, b'x'),
        c if is_dental(c) || c == b'z' => become_letter(stem, q, b's'),
        _ => false,
    }
}

fn before_mu(stem: &mut Word, q: usize) -> bool {
    match stem.at(q) {
        c if is_labial(c) && q > 0 && stem[q - 1] == b'm' => {
            stem.truncate(q);
            true
        }
        c if is_labial(c) => become_letter(stem, q, b'm'),
        c if is_palatal(c) => become_letter(stem, q, b'g'),
        c if is_dental(c) || c == b'z' => become_letter(stem, q, b's'),
        _ => false,
    }
}

fn before_tau(stem: &mut Word, q: usize) -> bool {
    match stem.at(q) {
        c if is_labial(c) => become_letter(stem, q, b'p'),
        c if is_palatal(c) => become_letter(stem, q, b'k'),
        c if is_dental(c) || c == b'z' => become_letter(stem, q, b's'),
        _ => false,
    }
}

/// Merge the `k` of a perfect stem into the consonant before it.
pub fn merge_perfect_kappa(w: &mut Word) {
    if w.from_end(1) != b'k' {
        return;
    }
    let c = w.from_end(2);
    let merged = if is_dental(c) || c == b'z' {
        b'k'
    } else if is_labial(c) {
        b'f'
    } else if is_palatal(c) {
        b'x'
    } else if is_nasal(c) {
        c
    } else {
        return;
    };
    w.set_last(2, merged);
    w.pop();
}

/// Insert a nasal before the final consonant of a one-syllable stem.
pub fn add_nasal(w: &mut Word) {
    if syllables(w) > 1 {
        return;
    }
    if let Some(p) = accent_position(w, ULTIMA) {
        let c = w.at(p);
        let nasal = if is_labial(c) {
            b'm'
        } else if is_palatal(c) {
            b'g'
        } else {
            b'n'
        };
        w.insert(p, nasal);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn join(stem: &[u8], ending: &[u8]) -> String {
        let mut w = Word::from(stem);
        conjoin(&mut w, ending);
        String::from_utf8(w.to_vec()).unwrap()
    }

    #[test]
    fn stems_meet_endings() {
        assert_eq!(join(b"grab", b"sw"), "grayw");
        assert_eq!(join(b"a)g", b"sw"), "a)cw");
        assert_eq!(join(b"peiq", b"sw"), "peisw");
        assert_eq!(join(b"gegraf", b"tai"), "gegraptai");
        assert_eq!(join(b"gegraf", b"mai"), "gegrammai");
        assert_eq!(join(b"lu", b"sw"), "lusw");
    }

    #[test]
    fn nasals() {
        let mut w = Word::from(b"lab");
        add_nasal(&mut w);
        assert_eq!(&w[..], b"lamb");
    }
}
