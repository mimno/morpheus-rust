//! The grammatical description attached to every stem, ending and word.

use crate::consts::{dialect, flag, stemtype};
use crate::text::Word;
use std::ops::{Deref, DerefMut};

// Voices, persons, numbers, cases and genders are bit sets; tenses, moods and
// degrees are codes.
pub const ACTIVE: u8 = 1;
pub const MIDDLE: u8 = 2;
pub const PASSIVE: u8 = 4;
pub const MEDIO_PASS: u8 = MIDDLE | PASSIVE;

pub const INDICATIVE: u8 = 1;
pub const SUBJUNCTIVE: u8 = 2;
pub const OPTATIVE: u8 = 3;
pub const IMPERATIVE: u8 = 4;
pub const INFINITIVE: u8 = 5;
pub const PARTICIPLE: u8 = 6;
pub const GERUNDIVE: u8 = 7;
pub const SUPINE: u8 = 8;
pub const CONDITIONAL: u8 = 9;

pub const PRESENT: u8 = 1;
pub const IMPERF: u8 = 2 | 8;
pub const FUTURE: u8 = 3;
pub const AORIST: u8 = 4 | 8;
pub const PERFECT: u8 = 5;
pub const PLUPERF: u8 = 6;
pub const FUTPERF: u8 = 7 | 8;
pub const PASTABSOLUTE: u8 = 8;

pub const PERS1: u8 = 1;
pub const PERS2: u8 = 2;
pub const PERS3: u8 = 4;

pub const SINGULAR: u8 = 1;
pub const DUAL: u8 = 2;
pub const PLURAL: u8 = 4;

pub const NOMINATIVE: u8 = 1;
pub const GENITIVE: u8 = 2;
pub const DATIVE: u8 = 4;
pub const ACCUSATIVE: u8 = 8;
pub const VOCATIVE: u8 = 16;
pub const ABLATIVE: u8 = 32;

pub const MASCULINE: u8 = 1;
pub const FEMININE: u8 = 2;
pub const NEUTER: u8 = 4;
pub const ADVERBIAL: u8 = 8;

pub const COMPARATIVE: u8 = 1;
pub const SUPERLATIVE: u8 = 2;

/// The inflectional categories. A field is 0 when it does not apply.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Form {
    pub voice: u8,
    pub mood: u8,
    pub tense: u8,
    pub person: u8,
    pub number: u8,
    pub case: u8,
    pub degree: u8,
    pub gender: u8,
}

impl Form {
    /// The packed representation used in compiled ending files.
    pub fn to_bits(self) -> u32 {
        self.voice as u32
            | (self.mood as u32) << 3
            | (self.tense as u32) << 7
            | (self.person as u32) << 11
            | (self.number as u32) << 14
            | (self.case as u32) << 17
            | (self.degree as u32) << 23
            | (self.gender as u32) << 25
    }

    pub fn from_bits(b: u32) -> Form {
        let field = |shift: u32, width: u32| (b >> shift & ((1 << width) - 1)) as u8;
        Form {
            voice: field(0, 3),
            mood: field(3, 4),
            tense: field(7, 4),
            person: field(11, 3),
            number: field(14, 3),
            case: field(17, 6),
            degree: field(23, 2),
            gender: field(25, 4),
        }
    }
}

/// A set of the flags in [`crate::consts::flag`].
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Flags(u128);

pub const FLAG_BYTES: usize = 12;

impl Flags {
    pub fn of(n: u8) -> Flags {
        let mut f = Flags::default();
        f.add(n);
        f
    }
    fn bit(n: u8) -> u128 {
        debug_assert!(n >= 1 && n as usize <= FLAG_BYTES * 8);
        1 << (n - 1)
    }
    pub fn has(&self, n: u8) -> bool {
        self.0 & Self::bit(n) != 0
    }
    pub fn add(&mut self, n: u8) {
        self.0 |= Self::bit(n);
    }
    pub fn remove(&mut self, n: u8) {
        self.0 &= !Self::bit(n);
    }
    pub fn add_all(&mut self, other: Flags) {
        self.0 |= other.0;
    }
    pub fn overlaps(&self, other: Flags) -> bool {
        self.0 & other.0 != 0
    }
    pub fn is_empty(&self) -> bool {
        self.0 == 0
    }
    pub fn iter(self) -> impl Iterator<Item = u8> {
        (1..=(FLAG_BYTES * 8) as u8).filter(move |&n| self.has(n))
    }
    pub fn to_bytes(self) -> [u8; FLAG_BYTES] {
        let mut out = [0; FLAG_BYTES];
        out.copy_from_slice(&self.0.to_le_bytes()[..FLAG_BYTES]);
        out
    }
    pub fn from_bytes(b: &[u8]) -> Flags {
        let mut all = [0; 16];
        all[..FLAG_BYTES].copy_from_slice(&b[..FLAG_BYTES]);
        Flags(u128::from_le_bytes(all))
    }

    /// Move the flags that describe a preverb from `self` to `preverb`.
    pub fn move_preverb_flags(&mut self, preverb: &mut Flags) {
        for n in [
            flag::DISSIMILATION,
            flag::PREVB_AUGMENT,
            flag::ELIDE_PREVERB,
            flag::ROOT_PREVERB,
            flag::RAW_PREVERB,
            flag::UNASP_PREVERB,
            flag::APOCOPE,
            flag::DOUBLED_CONS,
        ] {
            if self.has(n) {
                self.remove(n);
                preverb.add(n);
            }
        }
    }
}

pub const MAX_DOMAINS: usize = 20;
const GROUP_BIT: u8 = 1 << ((flag::GROUP_NAME - 1) % 8);

/// Everything known about a piece of a word except its spelling.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Info {
    pub form: Form,
    pub stemtype: u32,
    pub derivtype: u32,
    pub dialect: i16,
    pub region: u32,
    pub flags: Flags,
    /// Authors and genres the form is restricted to, ending at the first 0.
    pub domains: [u8; MAX_DOMAINS + 1],
}

impl Info {
    pub fn has(&self, n: u8) -> bool {
        self.flags.has(n)
    }

    pub fn domains(&self) -> &[u8] {
        let n = self
            .domains
            .iter()
            .position(|&d| d == 0)
            .unwrap_or(self.domains.len());
        &self.domains[..n]
    }

    pub fn add_domain(&mut self, d: u8) {
        let n = self.domains().len();
        if n < MAX_DOMAINS && !self.domains[..n].contains(&d) {
            self.domains[n] = d;
        }
    }

    /// `is_group` has a number too large for the flag set. In the original
    /// program it lands on a bit of the second domain, and the two are told
    /// apart nowhere, so the same bit is used here.
    pub fn is_group_name(&self) -> bool {
        self.domains[1] & GROUP_BIT != 0
    }
    pub fn set_group_name(&mut self) {
        self.domains[1] |= GROUP_BIT;
    }

    pub fn is_nominal(&self) -> bool {
        self.stemtype & stemtype::NOUNSTEM != 0
    }
    pub fn is_adjectival(&self) -> bool {
        self.stemtype & stemtype::ADJSTEM != 0
    }
    pub fn is_verbal(&self) -> bool {
        self.stemtype & stemtype::PPARTMASK != 0
    }
    pub fn is_participle(&self) -> bool {
        self.form.mood == PARTICIPLE
    }
}

/// A piece of a word (stem, ending, augment...) and its description.
#[derive(Clone, Copy, Default, Debug)]
pub struct Piece {
    pub info: Info,
    pub text: Word,
}

impl Deref for Piece {
    type Target = Info;
    fn deref(&self) -> &Info {
        &self.info
    }
}
impl DerefMut for Piece {
    fn deref_mut(&mut self) -> &mut Info {
        &mut self.info
    }
}

/// A word under construction or analysis, and its pieces.
#[derive(Clone, Copy, Default, Debug)]
pub struct GkWord {
    pub info: Info,
    pub lemma: Word,
    /// The lemma as the stem index has it, without the preverbs of a compound.
    pub entry: Word,
    pub preverb: Piece,
    pub augment: Piece,
    pub stem: Piece,
    pub suffix: Piece,
    pub ending: Piece,
    pub raw_preverb: Word,
    pub raw_word: Word,
    pub work_word: Word,
    pub crasis: Word,
}

impl Deref for GkWord {
    type Target = Info;
    fn deref(&self) -> &Info {
        &self.info
    }
}
impl DerefMut for GkWord {
    fn deref_mut(&mut self) -> &mut Info {
        &mut self.info
    }
}

/// Combine two dialect restrictions, or `None` if they have no dialect in
/// common. 0 restricts nothing.
pub fn and_dialect(a: i16, b: i16) -> Option<i16> {
    match (a, b) {
        (0, d) | (d, 0) => Some(d),
        _ if a & b == 0 => None,
        _ => Some(a & b),
    }
}

/// An ordering key for a bit set. (Not quite the lowest bit: the masks are
/// 1, 3, 6, 10, 15...)
fn rank(n: u8) -> i32 {
    let mut mask = 0;
    for i in 0..32 {
        mask += i;
        if n as i32 & mask != 0 {
            return n as i32 & mask;
        }
    }
    0
}

/// The order in which endings and forms are listed.
pub fn compare_info(a: &Info, b: &Info) -> i32 {
    let by = |x: i32, y: i32| if x != y { Some(x - y) } else { None };
    let flag = |n: u8| by(a.has(n) as i32, b.has(n) as i32);
    let (f, g) = (a.form, b.form);
    let code = |x: u8, y: u8| by(x as i32, y as i32);
    let case_key = |f: &Form| 1000 * f.number as i32 + 10 * rank(f.case) + rank(f.gender);
    let person_key = |f: &Form| 10 * f.number as i32 + f.person as i32;

    by(
        (a.stemtype & stemtype::STEMTYPE) as i32,
        (b.stemtype & stemtype::STEMTYPE) as i32,
    )
    .or_else(|| flag(flag::ITERATIVE))
    .or_else(|| code(f.tense, g.tense))
    .or_else(|| code(f.voice, g.voice))
    .or_else(|| code(f.mood, g.mood))
    .or_else(|| code(f.degree, g.degree))
    .or_else(|| {
        (f.case != 0 && g.case != 0)
            .then(|| by(case_key(&f), case_key(&g)))
            .flatten()
    })
    .or_else(|| {
        (f.gender != 0 && g.gender != 0)
            .then(|| by(rank(f.gender), rank(g.gender)))
            .flatten()
    })
    .or_else(|| flag(flag::UNAUGMENTED))
    .or_else(|| {
        (f.person != 0 && g.person != 0)
            .then(|| by(person_key(&f), person_key(&g)))
            .flatten()
    })
    .or_else(|| {
        (f.number != 0 && g.number != 0)
            .then(|| by(rank(g.number), rank(f.number)))
            .flatten()
    })
    .or_else(|| {
        by(
            (b.dialect & dialect::PARADIGM) as i32,
            (a.dialect & dialect::PARADIGM) as i32,
        )
    })
    .or_else(|| {
        by(
            (b.dialect & dialect::ATTIC) as i32,
            (a.dialect & dialect::ATTIC) as i32,
        )
    })
    .or_else(|| by(a.dialect as i32, b.dialect as i32))
    .unwrap_or(0)
}

pub fn compare_words(a: &GkWord, b: &GkWord) -> i32 {
    [
        compare_info(&a.ending, &b.ending),
        compare_info(&a.stem, &b.stem),
        compare_info(&b.augment, &a.augment),
        compare_info(&a.preverb, &b.preverb),
    ]
    .into_iter()
    .find(|&c| c != 0)
    .unwrap_or(0)
}

/// Binary search as the original does it: the entry with `compare(entry) == 0`
/// that bisection happens to hit first.
pub fn search<T>(table: &[T], compare: impl Fn(&T) -> i32) -> Result<usize, usize> {
    let (mut low, mut high, mut mid) = (0isize, table.len() as isize - 1, 0);
    while low <= high {
        mid = (low + high) / 2;
        match compare(&table[mid as usize]) {
            0 => return Ok(mid as usize),
            c if c < 0 => high = mid - 1,
            _ => low = mid + 1,
        }
    }
    Err(mid as usize)
}

/// Like [`search`], but fall back to the last entry not after the key.
pub fn search_near<T>(table: &[T], compare: impl Fn(&T) -> i32) -> usize {
    match search(table, &compare) {
        Ok(i) => i,
        Err(0) => 0,
        Err(mid) => {
            let mut i = mid - 1;
            while i < table.len() && compare(&table[i]) >= 0 {
                i += 1;
            }
            i.saturating_sub(1)
        }
    }
}
