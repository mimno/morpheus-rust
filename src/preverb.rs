//! Attaching preverbs to stems, and recognizing them at the start of words.

use crate::augment::augment_simply;
use crate::consts::{dialect::*, flag::*};
use crate::form::*;
use crate::greek::*;
use crate::keys::{Keys, Target};
use crate::text::*;

/// A line of a rule file that relates two spellings.
#[derive(Clone, Copy, Debug)]
pub struct Rule {
    /// The underlying or raw spelling.
    pub from: Word,
    /// What it contracts to, or stands for.
    pub to: Word,
    pub info: Info,
}

/// Parse a rule file. Contraction tables (`vowels`) mark a result that merely
/// repeats the vowels, such as `eu` from `eu`, with a diaeresis.
pub fn read_rules(data: &[u8], keys: &Keys, vowels: bool) -> Vec<Rule> {
    let mut word = GkWord::default();
    table_lines(data)
        .map(|line| {
            let (from, rest) = split_key(line).unwrap_or_default();
            let (to, rest) = split_key(rest).unwrap_or_default();
            let mut rule = Rule {
                from: from.into(),
                to: to.into(),
                info: Info::default(),
            };
            if vowels && from.len() > 1 && to.starts_with(from) {
                rule.to.insert(1, DIAERESIS);
            }
            word.preverb.flags = Flags::default();
            keys.scan(rest, &mut word, Target::Separate(&mut rule.info), None);
            rule.info.flags.add_all(word.preverb.flags);
            rule
        })
        .collect()
}

pub struct Preverbs {
    lang: Lang,
    table: Vec<Rule>,
}

fn replace_first(w: &mut Word, pairs: &[(&[u8], &[u8])]) {
    for i in 0..w.len() {
        for (from, to) in pairs {
            if w[i..].starts_with(from) {
                let rest = Word::from(&w[i + from.len()..]);
                w.set_tail(i, to);
                w.cat(&rest);
                return;
            }
        }
    }
}

/// Use dialect variants of a preverb.
fn apply_variants(flags: Flags, w: &mut Word) {
    if flags.has(SIG_TO_CI) {
        for i in 0..w.len() {
            if w[i..].starts_with(b"su") {
                w[i] = b'c';
            }
        }
    }
    let variants: [(u8, &[(&[u8], &[u8])]); 7] = [
        (SHORT_EIS, &[(b"eis", b"es"), (b"ei)s", b"e)s")]),
        (PROS_TO_POTI, &[(b"pros", b"poti")]),
        (PROS_TO_PROTI, &[(b"pros", b"proti")]),
        (META_TO_PEDA, &[(b"meta", b"peda")]),
        (UPO_TO_UPAI, &[(b"upo", b"upai"), (b"u(po", b"u(pai")]),
        (PARA_TO_PARAI, &[(b"para", b"parai")]),
        (UPER_TO_UPEIR, &[(b"uper", b"upeir"), (b"u(per", b"u(peir")]),
    ];
    for (n, pairs) in variants {
        if flags.has(n) {
            replace_first(w, pairs);
        }
    }
    if flags.has(EN_TO_ENI) {
        for i in 0..w.len() {
            for en in [&b"e)n"[..], b"en"] {
                if w[i..].starts_with(en) && w.at(i + en.len()) != b'i' {
                    w.insert(i + en.len(), b'i');
                    return;
                }
            }
        }
    }
}

/// Adapt the end of a preverb to the word that follows, which may change too.
fn assimilate(word: &mut Word, pb: &mut Word, flags: &mut Flags) {
    strip_accents(pb);
    let c = word.at(0);
    let rough = breathing(word) == Some(ROUGH);
    let elide = flags.has(ELIDE_PREVERB);
    let pro_or_peri = pb.ends_with(b"peri") || pb.ends_with(b"proti");
    if pro_or_peri && elide {
        pb.pop();
    } else if pb.ends_with(b"mfi") {
        if flags.has(DISSIMILATION) {
            pb.set_last(2, b'p');
            if is_vowel(c) {
                pb.pop();
            }
            if rough {
                pb.set_last(1, b'f');
                flags.remove(DISSIMILATION);
            }
        } else if c == b'i' || elide {
            pb.pop();
        }
    } else if pb.ends_with(b"nti") && is_vowel(c) {
        if c != b'o' || elide {
            pb.pop();
        }
        if pb.from_end(1) == b't' && rough && !flags.has(UNASP_PREVERB) {
            pb.set_last(1, b'q');
        }
    } else if is_vowel(c) {
        if pro_or_peri || pb.ends_with(b"pro") {
            pb.push(b'+');
        } else {
            let last = pb.from_end(1);
            if is_vowel(last) && (last != b'i' || pb.from_end(2) != b'd') {
                pb.pop();
            }
            let last = pb.from_end(1);
            if last == b'k' {
                pb.set_last(1, b'c');
            } else if is_unaspirated(last) && rough && !flags.has(UNASP_PREVERB) {
                pb.set_last(1, aspirated(last));
            }
        }
    } else {
        match pb.from_end(1) {
            b't' if c == b's' => pb.pop(),
            b't' if c == b'd' || c == b'n' || c == b'k' || is_labial(c) || is_liquid(c) => {
                pb.set_last(1, c)
            }
            b'p' if c == b'b' => pb.set_last(1, b'b'),
            b'n' if is_labial(c) || c == b'm' || c == b'y' => pb.set_last(1, b'm'),
            b'n' if is_palatal(c) => pb.set_last(1, b'g'),
            b'n' if is_liquid(c) => pb.set_last(1, c),
            b'n' if (c == b's' || c == b'z') && pb.from_end(2) == b'u' => {
                if c == b'z' || is_stop(word.at(1)) {
                    pb.pop();
                } else {
                    pb.set_last(1, b's');
                }
            }
            v if c == b'r' && is_vowel(v) && !flags.has(RAW_PREVERB) => word.insert(0, b'r'),
            _ => {}
        }
    }
    strip_breath(word);
}

/// The spelling of a Latin preverb before `word`.
fn latin_preverb(pb: &[u8], word: &[u8], flags: Flags) -> Word {
    let c = word.at(0);
    let mut out = Word::from(pb);
    if pb == b"circum" && c == b'i' {
        out.pop();
    }
    if flags.has(D_PREVB) {
        out = pb.into();
        out.push(b'd');
    }
    if flags.has(T_PREVB) && pb == b"re" {
        out = b"ret".into();
    }
    // The last letter of the plain preverb, even if a letter was added.
    let t = pb.len().saturating_sub(1);
    let mut replace = |c: u8| {
        if t < out.len() {
            out[t] = c;
        }
    };
    match pb {
        b"sub" | b"ob" if in_any(b"cfgp", c) => replace(c),
        b"sub" if in_any(b"rm", c) => replace(c),
        b"sub" if c == b's' => out.truncate(t),
        b"ex" if c == b'f' => replace(c),
        b"ex" if !in_set(b"aeioucpqt", c) => replace(LONG_MARK),
        b"trans" if in_any(b"ijdlmn", c) => out.truncate(t - 1),
        b"trans" if c == b's' => out.truncate(t),
        b"dis" if word.starts_with(b"di") => {}
        b"dis" if in_any(b"bdglmnrv", c) => out.truncate(t),
        b"dis" if c == b'f' => replace(c),
        b"in" if c == b'l' => replace(c),
        b"in" | b"con" if in_any(b"bpm", c) => replace(b'm'),
        b"con" if in_any(b"rl", c) => replace(c),
        b"con" if c == b'n' => replace(LONG_MARK),
        b"ad" if in_any(b"cflnpst", c) => out.set_last(1, c),
        b"ad" if c == b'g' => out.truncate(t),
        _ => {}
    }
    out
}

fn in_any(set: &[u8], c: u8) -> bool {
    set.contains(&c)
}

impl Preverbs {
    pub fn new(lang: Lang, table: Vec<Rule>) -> Preverbs {
        Preverbs { lang, table }
    }

    /// Put the preverb `pb` in front of `word`. `flags` say how, and are
    /// updated with what was done.
    pub fn attach(&self, word: &mut Word, pb: &[u8], flags: &mut Flags) {
        if flags.has(INDECLFORM) {
            return;
        }
        if !self.lang.is_greek() && !flags.has(RAW_PREVERB) {
            let mut out = latin_preverb(pb, word, *flags);
            out.cat(word);
            *word = out;
            return;
        }
        // Where a consonant is doubled, the result replaces only what follows
        // the vowels before that consonant.
        let mut start = 0;
        let mut rest = *word;
        if flags.has(DOUBLED_CONS) {
            start = word.iter().take_while(|&&c| !is_cons(c)).count();
            if start < word.len() {
                rest.insert(start, word[start]);
            }
        }
        let mut out;
        if flags.has(RAW_PREVERB) {
            out = pb.into();
            self.combine(&mut out, false, flags);
            if is_vowel(out.from_end(1)) && is_vowel(word.at(start)) {
                out.push(DIAERESIS);
            }
            apply_variants(*flags, &mut out);
        } else {
            out = Word::new();
            self.expand(pb, &mut out, &mut Info::default());
            if out.is_empty() {
                out = pb.into();
            }
            strip_accents(&mut out);
            if flags.has(APOCOPE) && matches!(out.from_end(1), b'a' | b'o') {
                out.pop();
            }
            if flags.has(IOTA_INTENS) && out.from_end(1) == b'n' {
                out.push(b'i');
            }
            self.combine(&mut out, flags.has(UNASP_PREVERB), flags);
            apply_variants(*flags, &mut out);
            assimilate(&mut rest, &mut out, flags);
        }
        strip_breath(&mut rest);
        out.cat_word(&rest);
        word.set_tail(start, &out);
    }

    /// Join the members of a comma-separated list of preverbs.
    fn combine(&self, pb: &mut Word, unaspirated: bool, flags: &mut Flags) {
        let mut inner = Flags::of(HAS_PREVERB);
        if unaspirated {
            inner.add(UNASP_PREVERB);
        }
        if flags.has(EN_TO_ENI) {
            inner.add(EN_TO_ENI);
        }
        let mut augmented = false;
        let mut augment_last = |w: &mut Word, flags: &mut Flags| {
            if !w.contains(&b',') && flags.has(PREVB_AUGMENT) && !augmented {
                augment_simply(w);
                flags.add(HAS_AUGMENT);
                augmented = true;
            }
        };
        augment_last(pb, flags);
        while let Some(comma) = pb.iter().position(|&c| c == b',') {
            let mut rest = Word::from(&pb[comma + 1..]);
            augment_last(&mut rest, flags);
            self.attach(&mut rest, &pb[..comma], &mut inner);
            *pb = rest;
        }
    }

    /// Analyze `raw` as a sequence of preverbs. `full` becomes their
    /// dictionary forms, separated by commas.
    pub fn expand(&self, raw: &[u8], full: &mut Word, info: &mut Info) -> bool {
        if raw.is_empty() {
            return false;
        }
        if raw.contains(&b',') {
            *full = raw.into();
            return true;
        }
        let mut rest = Word::from(raw);
        strip_accents(&mut rest);
        self.expand_rest(&mut rest, full, info)
    }

    fn expand_rest(&self, rest: &mut Word, full: &mut Word, info: &mut Info) -> bool {
        if rest.is_empty() {
            return true;
        }
        let (start_rest, start_full, start_info) = (*rest, *full, *info);
        let mut preverb = Word::new();
        let mut flags = Flags::default();
        loop {
            let Some(lemma) = self.next(rest, &mut preverb, info) else {
                return false;
            };
            if !full.is_empty() {
                full.push(b',');
            }
            full.cat(&lemma);
            if !self.can_precede(&preverb, rest, 0, &mut flags) {
                return false;
            }
            if self.expand_rest(rest, full, info) {
                if flags.has(UNASP_PREVERB) {
                    info.flags.add(UNASP_PREVERB);
                }
                return true;
            }
            (*rest, *full, *info) = (start_rest, start_full, start_info);
        }
    }

    /// Like [`Self::expand`], starting afresh.
    pub fn recognize(&self, raw: &[u8], full: &mut Word, info: &mut Info) -> bool {
        if raw.is_empty() {
            return false;
        }
        full.clear();
        info.flags = Flags::default();
        self.expand(raw, full, info)
    }

    /// Cut the next preverb in the table, after `previous`, off the front of
    /// `word`. Returns its dictionary form and sets `previous` to its spelling.
    pub fn next(&self, word: &mut Word, previous: &mut Word, info: &mut Info) -> Option<Word> {
        let start = if previous.is_empty() {
            0
        } else {
            let p = self
                .table
                .iter()
                .position(|r| previous.starts_with(&r.from));
            p.map_or(self.table.len(), |i| i + 1)
        };
        for r in &self.table[start..] {
            if !word.starts_with(&r.from) {
                continue;
            }
            *previous = r.from;
            *word = word[r.from.len()..].into();
            if info.flags.overlaps(r.info.flags) && info.has(RAW_PREVERB) {
                continue;
            }
            info.flags.add_all(r.info.flags);
            if r.info.dialect != 0 {
                info.dialect = r.info.dialect;
            }
            return Some(r.to);
        }
        None
    }

    pub fn is_spelling(&self, s: &[u8]) -> bool {
        self.table.iter().any(|r| r.from[..] == *s)
    }

    /// Can the spelling `pb` of a preverb occur before `rest`? Notes in `flags`
    /// what is special about the combination, and restores the initial
    /// breathing of `rest`.
    pub fn can_precede(&self, pb: &[u8], rest: &mut Word, dialect: i16, flags: &mut Flags) -> bool {
        if rest.is_empty() {
            true
        } else if self.lang.is_greek() {
            can_precede_greek(pb, rest, dialect, flags)
        } else {
            can_precede_latin(pb, rest, flags)
        }
    }
}

fn can_precede_latin(pb: &[u8], rest: &[u8], flags: &mut Flags) -> bool {
    let c = rest[0];
    if matches!(pb, b"red" | b"prod") {
        flags.add(D_PREVB);
        return true;
    }
    if pb == b"amb" && !in_any(b"aeiou", c) {
        return false;
    }
    let assimilates = match pb {
        b"circum" => c == b'i',
        b"sub" => in_any(b"cfgpmr", c),
        b"ob" => in_any(b"cfgp", c),
        b"ex" | b"ec" => !in_any(b"aeioucpqtf", c),
        b"trans" => in_any(b"ijdlmns", c),
        b"dis" => !rest.starts_with(b"di") && in_any(b"bdglmnrvf", c),
        b"in" => in_any(b"blpm", c),
        b"con" => in_any(b"bpmrln", c),
        b"ad" => in_any(b"cfglnprst", c),
        _ => false,
    };
    if assimilates {
        flags.add(RAW_PREVERB);
    }
    true
}

fn can_precede_greek(pb: &[u8], rest: &mut Word, dialect: i16, flags: &mut Flags) -> bool {
    if flags.has(DISSIMILATION) && !next_cons_rough(rest) {
        return false;
    }
    let mut bare = Word::from(pb);
    strip_accents(&mut bare);
    strip_breath(&mut bare);
    let (last, last2, last3) = (bare.from_end(1), bare.from_end(2), bare.from_end(3));
    let c = rest[0];
    if is_cons(last)
        && last != b's'
        && last2 != b'e'
        && is_cons(c)
        && last2 != b'u'
        && last3 != b's'
    {
        flags.add(APOCOPE);
    }
    let breath = breathing(rest);
    match last {
        b'q' | b'f' => {
            if !is_vowel(c) {
                return false;
            }
            if pb.from_end(2) == b'm' && last == b'f' {
                flags.add(ELIDE_PREVERB);
                return true;
            }
            flags.remove(UNASP_PREVERB);
            match breath {
                None => add_breath(rest, ROUGH),
                Some(SMOOTH) => return false,
                _ => {}
            }
        }
        b't' | b'p' if is_vowel(c) && breath != Some(SMOOTH) => {
            if and_dialect(dialect, AEOLIC | IONIC).is_some() {
                flags.add(UNASP_PREVERB);
                return true;
            }
            return breath.is_none();
        }
        b'c' if !is_vowel(c) => return false,
        b'u' if c != b's' && c != b'z' => return false,
        _ => {}
    }
    let c = rest[0];
    let changes_nasal = is_palatal(c) || is_labial(c) || in_any(b"cylrm", c);
    if changes_nasal && last == b'n' {
        flags.add(RAW_PREVERB);
        flags.add(POETIC);
        return true;
    }
    if last == b'i' && last2 == b'd' && !is_vowel(c) {
        return false;
    }
    if last == b'g' && !is_palatal(c) {
        return false;
    }
    if last2 == b'u' || (last2 == b'e' && last3 != b'p') {
        return match last {
            b'g' => is_palatal(c) || c == b'c',
            b'm' => is_labial(c) || c == b'y' || c == b'm',
            b'l' => c == b'l',
            b'r' => c == b'r' || (last2 != b'u' && is_vowel(c)),
            _ => true,
        };
    }
    if is_vowel(last) && is_vowel(c) && !bare.ends_with(b"di") {
        flags.add(RAW_PREVERB);
        if last3 != b'p' && last2 != b'r' {
            flags.add(POETIC);
            return true;
        }
    }
    if is_vowel(last) && c == b'r' {
        if rest.at(1) != b'r' {
            flags.add(RAW_PREVERB);
            flags.add(POETIC);
            rest.insert(1, ROUGH);
        } else {
            rest[1] = ROUGH;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn attach(lang: Lang, pb: &[u8], word: &[u8]) -> String {
        let mut w = Word::from(word);
        Preverbs::new(lang, Vec::new()).attach(&mut w, pb, &mut Flags::default());
        String::from_utf8(w.to_vec()).unwrap()
    }

    #[test]
    fn greek_assimilation() {
        assert_eq!(attach(Lang::Greek, b"a)po/", b"i(/hmi"), "a)fi/hmi");
        assert_eq!(
            attach(Lang::Greek, b"su/n", b"ba/llw"),
            "su)mba/llw".replace(")", "")
        );
        assert_eq!(attach(Lang::Greek, b"e)k", b"e)/ballon"), "e)ce/ballon");
        assert_eq!(attach(Lang::Greek, b"kata/", b"ba/llw"), "kataba/llw");
    }

    #[test]
    fn latin_assimilation() {
        assert_eq!(attach(Lang::Latin, b"ad", b"fero"), "affero");
        assert_eq!(attach(Lang::Latin, b"in", b"pono"), "impono");
        assert_eq!(attach(Lang::Latin, b"con", b"locus"), "collocus");
        assert_eq!(attach(Lang::Latin, b"trans", b"do"), "trado");
        assert_eq!(attach(Lang::Latin, b"ab", b"eo"), "abeo");
    }
}
