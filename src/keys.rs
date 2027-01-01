//! The vocabulary of keywords used in stem files, ending tables and output.

use crate::consts::{dialect, flag, region, stemtype};
use crate::form::*;
use crate::greek::compare_bytes;
use crate::sort::qsort;
use crate::text::*;

const STEM_CLASSES: &[(&str, u32)] = &[
    (
        "adj1",
        stemtype::ADJSTEM | stemtype::DECL1 | stemtype::DECL2,
    ),
    (
        "adj2",
        stemtype::ADJSTEM | stemtype::DECL1 | stemtype::DECL2,
    ),
    ("adj3", stemtype::ADJSTEM | stemtype::DECL3),
    ("noun1", stemtype::NOUNSTEM | stemtype::DECL1),
    ("noun2", stemtype::NOUNSTEM | stemtype::DECL2),
    ("noun3", stemtype::NOUNSTEM | stemtype::DECL3),
    ("noun4", stemtype::NOUNSTEM | stemtype::DECL4),
    ("noun5", stemtype::NOUNSTEM | stemtype::DECL5),
    (
        "indecl1",
        stemtype::INDECL | stemtype::NOUNSTEM | stemtype::DECL1,
    ),
    (
        "indecl2",
        stemtype::INDECL | stemtype::NOUNSTEM | stemtype::DECL2,
    ),
    (
        "indecl3",
        stemtype::INDECL | stemtype::NOUNSTEM | stemtype::DECL3,
    ),
    (
        "pron1",
        stemtype::INDECL | stemtype::NOUNSTEM | stemtype::DECL1 | stemtype::DECL2,
    ),
    (
        "pron3",
        stemtype::INDECL | stemtype::NOUNSTEM | stemtype::DECL3,
    ),
    ("pp_pr", stemtype::PP_PR),
    ("pp_fu", stemtype::PP_FU),
    ("pp_ao", stemtype::PP_AO),
    ("pp_pf", stemtype::PP_PF),
    ("pp_pp", stemtype::PP_PP),
    ("pp_ap", stemtype::PP_AP),
    ("pp_fp", stemtype::PP_FP),
    ("pp_p4", stemtype::PP_SU),
    ("pp_va", stemtype::PP_VA),
    ("pp_vn", stemtype::PP_VN),
    ("verbstem", stemtype::VERBSTEM),
    ("prim_deriv", stemtype::VERBSTEM | stemtype::PRIM_CONJ),
    ("reg_deriv", stemtype::VERBSTEM | stemtype::REG_CONJ),
    ("indecl", stemtype::INDECL),
];

const DEGREES: &[(&str, u32)] = &[
    ("comp", COMPARATIVE as u32),
    ("comparative", COMPARATIVE as u32),
    ("superl", SUPERLATIVE as u32),
    ("superlative", SUPERLATIVE as u32),
];

const PERSONS: &[(&str, u32)] = &[
    ("1st", PERS1 as u32),
    ("first", PERS1 as u32),
    ("pers1", PERS1 as u32),
    ("2nd", PERS2 as u32),
    ("second", PERS2 as u32),
    ("pers2", PERS2 as u32),
    ("3rd", PERS3 as u32),
    ("third", PERS3 as u32),
    ("pers3", PERS3 as u32),
];

const GENDERS: &[(&str, u32)] = &[
    ("masc", MASCULINE as u32),
    ("masculine", MASCULINE as u32),
    ("fem", FEMININE as u32),
    ("feminine", FEMININE as u32),
    ("neut", NEUTER as u32),
    ("neuter", NEUTER as u32),
    ("masc/neut", (MASCULINE | NEUTER) as u32),
    ("masc/fem", (MASCULINE | FEMININE) as u32),
    ("masc/fem/neut", (MASCULINE | FEMININE | NEUTER) as u32),
    ("common", (MASCULINE | FEMININE | NEUTER) as u32),
    ("adverbial", ADVERBIAL as u32),
];

const CASES: &[(&str, u32)] = &[
    ("nom/voc", (NOMINATIVE | VOCATIVE) as u32),
    ("nom/acc", (NOMINATIVE | ACCUSATIVE) as u32),
    ("nom/voc/acc", (NOMINATIVE | VOCATIVE | ACCUSATIVE) as u32),
    ("gen/dat", (GENITIVE | DATIVE) as u32),
    ("nom", NOMINATIVE as u32),
    ("nominative", NOMINATIVE as u32),
    ("gen", GENITIVE as u32),
    ("genitive", GENITIVE as u32),
    ("abl/dat", (ABLATIVE | DATIVE) as u32),
    ("dat/abl", (ABLATIVE | DATIVE) as u32),
    ("ablative/dative", (ABLATIVE | DATIVE) as u32),
    ("dative/ablative", (ABLATIVE | DATIVE) as u32),
    ("abl", ABLATIVE as u32),
    ("ablative", ABLATIVE as u32),
    ("dat", DATIVE as u32),
    ("dative", DATIVE as u32),
    ("acc", ACCUSATIVE as u32),
    ("accusative", ACCUSATIVE as u32),
    ("voc", VOCATIVE as u32),
    ("voctive", VOCATIVE as u32),
];

const NUMBERS: &[(&str, u32)] = &[
    ("sg", SINGULAR as u32),
    ("sing", SINGULAR as u32),
    ("singular", SINGULAR as u32),
    ("pl", PLURAL as u32),
    ("plural", PLURAL as u32),
    ("dual", DUAL as u32),
];

const TENSES: &[(&str, u32)] = &[
    ("pres", PRESENT as u32),
    ("present", PRESENT as u32),
    ("fut", FUTURE as u32),
    ("future", FUTURE as u32),
    ("aor", AORIST as u32),
    ("aorist", AORIST as u32),
    ("perf", PERFECT as u32),
    ("perfect", PERFECT as u32),
    ("imperf", IMPERF as u32),
    ("imperfect", IMPERF as u32),
    ("plup", PLUPERF as u32),
    ("pluperfect", PLUPERF as u32),
    ("futperf", FUTPERF as u32),
    ("futperfect", FUTPERF as u32),
    ("pastabs", PASTABSOLUTE as u32),
    ("pastabsolute", PASTABSOLUTE as u32),
];

const VOICES: &[(&str, u32)] = &[
    ("mid", MIDDLE as u32),
    ("middle", MIDDLE as u32),
    ("act", ACTIVE as u32),
    ("active", ACTIVE as u32),
    ("pass", PASSIVE as u32),
    ("passive", PASSIVE as u32),
    ("dep", (ACTIVE | MIDDLE) as u32),
    ("mp", MEDIO_PASS as u32),
    ("medio_pass", MEDIO_PASS as u32),
    ("medio-pass", MEDIO_PASS as u32),
];

const MOODS: &[(&str, u32)] = &[
    ("ind", INDICATIVE as u32),
    ("indic", INDICATIVE as u32),
    ("indicative", INDICATIVE as u32),
    ("subj", SUBJUNCTIVE as u32),
    ("subjunc", SUBJUNCTIVE as u32),
    ("subjunctive", SUBJUNCTIVE as u32),
    ("part", PARTICIPLE as u32),
    ("partic", PARTICIPLE as u32),
    ("participle", PARTICIPLE as u32),
    ("opt", OPTATIVE as u32),
    ("optat", OPTATIVE as u32),
    ("optative", OPTATIVE as u32),
    ("imperat", IMPERATIVE as u32),
    ("imperative", IMPERATIVE as u32),
    ("inf", INFINITIVE as u32),
    ("infin", INFINITIVE as u32),
    ("infinitive", INFINITIVE as u32),
    ("gerundive", GERUNDIVE as u32),
    ("supine", SUPINE as u32),
    ("cond", CONDITIONAL as u32),
    ("conditional", CONDITIONAL as u32),
];

const DIALECTS: &[(&str, u32)] = &[
    ("attic", dialect::ATTIC as u32),
    ("att", dialect::ATTIC as u32),
    ("epic", dialect::EPIC as u32),
    ("homeric", dialect::HOMERIC as u32),
    ("non_homeric_epic", dialect::NON_HOMERIC_EPIC as u32),
    ("doric", dialect::DORIC as u32),
    ("ionic", dialect::IONIC as u32),
    ("aeolic", dialect::AEOLIC as u32),
    ("parad_form", dialect::PARADIGM as u32),
    ("all_dial", dialect::ALL_DIAL as u32),
    ("ionic/homeric", (dialect::IONIC | dialect::HOMERIC) as u32),
    ("prose", dialect::PROSE as u32),
];

const REGIONS: &[(&str, u32)] = &[
    ("phocis", region::PHOCIS),
    ("locris", region::LOCRIS),
    ("elis", region::ELIS),
    ("locris", region::LOCRIS),
    ("laconia", region::LACONIA),
    ("heraclea", region::HERACLEA),
    ("megarid", region::MEGARID),
    ("argolid", region::ARGOLID),
    ("rhodes", region::RHODES),
    ("cos", region::COS),
    ("thera", region::THERA),
    ("cyrene", region::CYRENE),
    ("crete", region::CRETE),
    ("arcadia", region::ARCADIA),
    ("cyprus", region::CYPRUS),
    ("boeotia", region::BOEOTIA),
];

const FLAG_NAMES: &[(&str, u32)] = &[
    ("syll_augment", flag::SYLL_AUGMENT as u32),
    ("syll_aug", flag::SYLL_AUGMENT as u32),
    ("comp_only", flag::COMP_ONLY as u32),
    ("not_in_comp", flag::NOT_IN_COMPOSITION as u32),
    ("enclitic", flag::ENCLITIC as u32),
    ("proclitic", flag::PROCLITIC as u32),
    ("iterative", flag::ITERATIVE as u32),
    ("ant_acc", flag::ANT_ACC as u32),
    ("stem_acc", flag::STEM_ACC as u32),
    ("pen_acc", flag::STEM_ACC as u32),
    ("suff_acc", flag::SUFF_ACC as u32),
    ("ult_acc", flag::SUFF_ACC as u32),
    ("rec_acc", flag::REC_ACC as u32),
    ("needs_acc", flag::NEEDS_ACCENT as u32),
    ("contr", flag::CONTRACTED as u32),
    ("contracted", flag::CONTRACTED as u32),
    ("uncontr", flag::UNCONTR_END as u32),
    ("uncontr_end", flag::UNCONTR_END as u32),
    ("uncontracted", flag::UNCONTR_END as u32),
    ("uncontr_stem", flag::UNCONTR_STEM as u32),
    ("pers_name", flag::PERS_NAME as u32),
    ("is_group", flag::GROUP_NAME as u32),
    ("prevb_aug", flag::PREVB_AUGMENT as u32),
    ("prevb_augment", flag::PREVB_AUGMENT as u32),
    ("double_aug", flag::DOUBLE_AUGMENT as u32),
    ("double_augment", flag::DOUBLE_AUGMENT as u32),
    ("no_comp", flag::NO_COMP as u32),
    ("irreg_comp", flag::IRREG_COMP as u32),
    ("irrcomp", flag::IRREG_COMP as u32),
    ("irreg_superl", flag::IRREG_SUPERL as u32),
    ("irrsuperl", flag::IRREG_SUPERL as u32),
    ("short_pen", flag::SHORT_PEN as u32),
    ("long_pen", flag::LONG_PEN as u32),
    ("r_e_i_alpha", flag::R_E_I_ALPHA as u32),
    ("unaugmented", flag::UNAUGMENTED as u32),
    ("apocope", flag::APOCOPE as u32),
    ("has_augment", flag::HAS_AUGMENT as u32),
    ("nu_movable", flag::NU_MOVABLE as u32),
    ("interv_s_to_h", flag::INTERV_S_TO_H as u32),
    ("poetic", flag::POETIC as u32),
    ("dissimilation", flag::DISSIMILATION as u32),
    ("metath", flag::METATHESIS as u32),
    ("metathesis", flag::METATHESIS as u32),
    ("elide_preverb", flag::ELIDE_PREVERB as u32),
    ("root_preverb", flag::ROOT_PREVERB as u32),
    ("diminutive", flag::DIMINUTIVE as u32),
    ("early", flag::EARLY as u32),
    ("late", flag::LATE as u32),
    ("rare", flag::RARE as u32),
    ("raw_preverb", flag::RAW_PREVERB as u32),
    ("short_subj", flag::SHORT_SUBJ as u32),
    ("unasp_preverb", flag::UNASP_PREVERB as u32),
    ("redupl", flag::REDUPL as u32),
    ("attic_redupl", flag::ATTIC_REDUPL as u32),
    ("is_deriv", flag::IS_DERIV as u32),
    ("no_redupl", flag::NO_REDUPL as u32),
    ("n_infix", flag::N_INFIX as u32),
    ("syncope", flag::SYNCOPE as u32),
    ("impersonal", flag::IMPERSONAL as u32),
    ("indeclform", flag::INDECLFORM as u32),
    ("needs_rbreath", flag::NEEDS_RBREATH as u32),
    ("no_circumflex", flag::NO_CIRCUMFLEX as u32),
    ("causal", flag::CAUSAL as u32),
    ("intrans", flag::INTRANS as u32),
    ("tmesis", flag::TMESIS as u32),
    ("raw_sonant", flag::RAW_SONANT as u32),
    ("prodelision", flag::PRODELISION as u32),
    ("frequentat", flag::FREQUENTAT as u32),
    ("frequentative", flag::FREQUENTAT as u32),
    ("desiderative", flag::DESIDERATIVE as u32),
    ("impers", flag::IMPERSONAL as u32),
    ("later", flag::LATER as u32),
    ("double_redupl", flag::DOUBLE_REDUPL as u32),
    ("pres_redupl", flag::PRES_REDUPL as u32),
    ("ends_in_dig", flag::ENDS_IN_DIGAMMA as u32),
    ("ends_in_digamma", flag::ENDS_IN_DIGAMMA as u32),
    ("geog_name", flag::GEOG_NAME as u32),
    ("doubled_cons", flag::DOUBLED_CONS as u32),
    ("iota_intens", flag::IOTA_INTENS as u32),
    ("sig_to_ci", flag::SIG_TO_CI as u32),
    ("short_eis", flag::SHORT_EIS as u32),
    ("pros_to_poti", flag::PROS_TO_POTI as u32),
    ("pros_to_proti", flag::PROS_TO_PROTI as u32),
    ("meta_to_peda", flag::META_TO_PEDA as u32),
    ("upo_to_upai", flag::UPO_TO_UPAI as u32),
    ("para_to_parai", flag::PARA_TO_PARAI as u32),
    ("uper_to_upeir", flag::UPER_TO_UPEIR as u32),
    ("en_to_eni", flag::EN_TO_ENI as u32),
    ("a_priv", flag::A_PRIV as u32),
    ("a_copul", flag::A_COPUL as u32),
    ("metrical_long", flag::METRICAL_LONG as u32),
];

const PROSE_AUTHOR: u32 = 0o100;

/// What a keyword sets.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Stemtype,
    Derivtype,
    Domain,
    Degree,
    Person,
    Gender,
    Case,
    Number,
    Tense,
    Voice,
    Mood,
    Dialect,
    Region,
    Flag,
}

#[derive(Clone, Debug)]
pub struct Key {
    pub name: Vec<u8>,
    pub value: u32,
    kind: Kind,
}

/// The fixed keywords and those defined by the rule files of a language.
pub struct Keys {
    sorted: Vec<Key>,
    pub stemtypes: Vec<Key>,
    derivtypes: Vec<Key>,
    domains: Vec<Key>,
}

pub fn stem_class(name: &[u8]) -> Option<u32> {
    STEM_CLASSES
        .iter()
        .find(|(n, _)| n.as_bytes() == name)
        .map(|&(_, v)| v)
}

/// Parse a rule file with lines of the form `name number class`.
fn read_names(data: &[u8], kind: Kind, class: fn(&[u8]) -> u32) -> Vec<Key> {
    table_lines(data)
        .map(|line| {
            let mut fields = keys(line);
            let name = fields.next().unwrap_or_default().to_vec();
            let digits = std::str::from_utf8(fields.next().unwrap_or_default()).unwrap_or("");
            let radix = if digits.starts_with('0') { 8 } else { 10 };
            let number = u32::from_str_radix(digits, radix).unwrap_or(0);
            Key {
                name,
                value: number | class(fields.next().unwrap_or_default()),
                kind,
            }
        })
        .collect()
}

fn lookup(table: &[(&'static str, u32)], value: u32) -> &'static [u8] {
    let hit = table.iter().find(|&&(_, v)| value != 0 && v == value);
    hit.map_or(b"", |(name, _)| name.as_bytes())
}

fn lookup_key(table: &[Key], value: u32) -> &[u8] {
    table
        .iter()
        .find(|k| value != 0 && k.value == value)
        .map_or(b"", |k| &k.name)
}

/// Names of the members of a bit set; a name for several bits at once wins
/// over later names for each of them.
fn bit_names(table: &[(&'static str, u32)], mut bits: u32, sep: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    for &(name, v) in table {
        if v != 0 && bits & v == v {
            if !out.is_empty() {
                cat_long(&mut out, sep);
            }
            cat_long(&mut out, name.as_bytes());
            bits &= !v;
        }
    }
    out
}

/// Which description to extend when scanning keys into a [`GkWord`].
pub enum Target<'a> {
    Separate(&'a mut Info),
    Word,
    Stem,
    Ending,
    Preverb,
}

impl Target<'_> {
    fn get<'b>(&'b mut self, w: &'b mut GkWord) -> &'b mut Info {
        match self {
            Target::Separate(i) => i,
            Target::Word => &mut w.info,
            Target::Stem => &mut w.stem.info,
            Target::Ending => &mut w.ending.info,
            Target::Preverb => &mut w.preverb.info,
        }
    }
}

/// What [`Keys::scan`] found besides the keys it stored.
pub struct Scanned {
    pub has_stemtype: bool,
    /// Words that are not keys, separated by spaces.
    pub other: Vec<u8>,
}

impl Keys {
    pub fn new(stemtypes: &[u8], derivtypes: &[u8], domains: &[u8]) -> Keys {
        let stemtypes = read_names(stemtypes, Kind::Stemtype, |n| {
            stem_class(n).unwrap_or(u32::MAX)
        });
        let derivtypes = read_names(derivtypes, Kind::Derivtype, |n| {
            stem_class(n).unwrap_or(u32::MAX)
        });
        let prose = |c: &[u8]| if c == b"prose" { PROSE_AUTHOR } else { 0 };
        let domains = read_names(domains, Kind::Domain, prose);

        let mut sorted: Vec<Key> = Vec::new();
        sorted.extend_from_slice(&stemtypes);
        sorted.extend_from_slice(&derivtypes);
        sorted.extend_from_slice(&domains);
        for (kind, table) in [
            (Kind::Degree, DEGREES),
            (Kind::Person, PERSONS),
            (Kind::Gender, GENDERS),
            (Kind::Case, CASES),
            (Kind::Number, NUMBERS),
            (Kind::Tense, TENSES),
            (Kind::Voice, VOICES),
            (Kind::Mood, MOODS),
            (Kind::Dialect, DIALECTS),
            (Kind::Region, REGIONS),
            (Kind::Flag, FLAG_NAMES),
        ] {
            sorted.extend(table.iter().map(|&(n, value)| Key {
                name: n.as_bytes().to_vec(),
                value,
                kind,
            }));
        }
        qsort(&mut sorted, &mut |a, b| compare_bytes(&a.name, &b.name));
        Keys {
            sorted,
            stemtypes,
            derivtypes,
            domains,
        }
    }

    fn find(&self, name: &[u8]) -> Option<&Key> {
        search(&self.sorted, |k| compare_bytes(name, &k.name))
            .ok()
            .map(|i| &self.sorted[i])
    }

    /// The code of a keyword of any kind, or 0.
    pub fn value(&self, name: &[u8]) -> u32 {
        self.find(name).map_or(0, |k| k.value)
    }

    /// Record the keyword `name` in `info`; false if it is not a keyword.
    pub fn apply(&self, info: &mut Info, name: &[u8]) -> bool {
        let Some(key) = self.find(name) else {
            return false;
        };
        let v = key.value as u8;
        let form = &mut info.form;
        match key.kind {
            Kind::Stemtype => info.stemtype = key.value,
            Kind::Derivtype => info.derivtype = key.value,
            Kind::Domain => info.add_domain(v),
            Kind::Degree => form.degree = v,
            Kind::Person => form.person = v,
            Kind::Gender => form.gender |= v,
            Kind::Case => form.case |= v,
            Kind::Number => form.number = v,
            Kind::Tense => form.tense = v,
            Kind::Voice => {
                let switches = (v == ACTIVE && form.voice & MEDIO_PASS != 0)
                    || (v & MEDIO_PASS != 0 && form.voice == ACTIVE);
                form.voice = if switches { v } else { form.voice | v };
            }
            Kind::Mood => form.mood = v,
            Kind::Dialect => info.dialect |= key.value as i16,
            Kind::Region => info.region |= key.value,
            Kind::Flag if v == flag::GROUP_NAME => info.set_group_name(),
            Kind::Flag => info.flags.add(v),
        }
        true
    }

    /// Parse a list of keys. Most of them describe `want`, those after `not`
    /// go to `avoid`; the lemma, preverb, ending and crasis are set in `word`.
    pub fn scan(
        &self,
        text: &[u8],
        word: &mut GkWord,
        mut want: Target,
        avoid: Option<&mut Info>,
    ) -> Scanned {
        let mut other: Vec<u8> = Vec::new();
        let mut avoid = avoid;
        let mut avoiding = false;
        macro_rules! target {
            () => {
                match avoid.as_deref_mut() {
                    Some(a) if avoiding => a,
                    _ => want.get(word),
                }
            };
        }
        let mut fields = keys(text);
        while let Some(key) = fields.next() {
            let preverb = |word: &mut GkWord, text: &[u8]| word.preverb.text = text.into();
            match key {
                b"not" if avoid.is_none() => break,
                b"not" => avoiding = true,
                b"crasis" => word.crasis = fields.next().unwrap_or(key).into(),
                b"pb" | b"rpb" => {
                    preverb(word, fields.next().unwrap_or(key));
                    mark_preverb(target!(), key == b"rpb");
                }
                _ if self.apply(target!(), key) => {}
                _ => {
                    if let Some(s) = key.strip_prefix(b"end:") {
                        word.ending.text = s.into();
                    } else if let Some(s) = key.strip_prefix(b"pb:") {
                        preverb(word, s);
                        mark_preverb(target!(), false);
                    } else if let Some(s) = key.strip_prefix(b"rpb:") {
                        preverb(word, s);
                        mark_preverb(target!(), true);
                    } else if let Some(s) = key.strip_prefix(b"le:") {
                        word.lemma = s.into();
                    } else {
                        if !other.is_empty() {
                            cat_long(&mut other, b" ");
                        }
                        cat_long(&mut other, key);
                    }
                }
            }
        }
        if !word.preverb.text.is_empty() {
            let root = target!().has(flag::ROOT_PREVERB);
            if root {
                target!().flags.remove(flag::HAS_PREVERB);
            }
            mark_preverb(&mut word.info, root);
            mark_preverb(&mut word.stem, root);
        }
        let mut moved = word.preverb.flags;
        word.info.flags.move_preverb_flags(&mut moved);
        want.get(word).flags.move_preverb_flags(&mut moved);
        word.preverb.flags = moved;
        Scanned {
            has_stemtype: want.get(word).stemtype != 0,
            other,
        }
    }

    // ---- names ----------------------------------------------------------

    pub fn stemtype_name(&self, v: u32) -> &[u8] {
        lookup_key(&self.stemtypes, v)
    }
    pub fn derivtype_name(&self, v: u32) -> &[u8] {
        lookup_key(&self.derivtypes, v)
    }
    pub fn domain_names(&self, info: &Info, sep: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        for &d in info.domains() {
            if !out.is_empty() {
                out.extend_from_slice(sep);
            }
            out.extend_from_slice(lookup_key(&self.domains, d as u32));
            out.truncate(MAX_WORD - 1);
        }
        out
    }
}

fn mark_preverb(info: &mut Info, root: bool) {
    let (set, clear) = if root {
        (flag::ROOT_PREVERB, flag::HAS_PREVERB)
    } else {
        (flag::HAS_PREVERB, flag::ROOT_PREVERB)
    };
    info.flags.remove(clear);
    info.flags.add(set);
}

pub fn tense_name(f: Form) -> &'static [u8] {
    lookup(TENSES, f.tense as u32)
}
pub fn mood_name(f: Form) -> &'static [u8] {
    lookup(MOODS, f.mood as u32)
}
pub fn voice_name(f: Form) -> &'static [u8] {
    lookup(VOICES, f.voice as u32)
}
pub fn gender_name(f: Form) -> &'static [u8] {
    lookup(GENDERS, f.gender as u32)
}
pub fn case_name(f: Form) -> &'static [u8] {
    lookup(CASES, f.case as u32)
}
pub fn degree_name(f: Form) -> &'static [u8] {
    lookup(DEGREES, f.degree as u32)
}
pub fn person_name(f: Form) -> &'static [u8] {
    lookup(PERSONS, f.person as u32)
}
pub fn number_name(f: Form) -> &'static [u8] {
    lookup(NUMBERS, f.number as u32)
}

pub fn dialect_names(dialect: i16, sep: &[u8]) -> Vec<u8> {
    bit_names(DIALECTS, dialect as u16 as u32, sep)
}
pub fn region_names(region: u32, sep: &[u8]) -> Vec<u8> {
    bit_names(REGIONS, region, sep)
}

/// Names of the flags; `pretty` leaves out those of no interest to a reader.
pub fn flag_names(flags: Flags, sep: &[u8], pretty: bool) -> Vec<u8> {
    const INTERNAL: [u8; 12] = [
        flag::PERS_NAME,
        flag::SUFF_ACC,
        flag::STEM_ACC,
        flag::ANT_ACC,
        flag::NO_COMP,
        flag::SHORT_PEN,
        flag::LONG_PEN,
        flag::ACCENT_OPTIONAL,
        flag::NEEDS_ACCENT,
        flag::NOT_IN_COMPOSITION,
        flag::HAS_PREVERB,
        flag::HAS_AUGMENT,
    ];
    let mut out = Vec::new();
    for n in flags.iter().filter(|n| !pretty || !INTERNAL.contains(n)) {
        let name = lookup(FLAG_NAMES, n as u32);
        if !name.is_empty() {
            if !out.is_empty() {
                out.extend_from_slice(sep);
            }
            out.extend_from_slice(name);
        }
    }
    out
}

/// Append each part of a description that is not empty, preceded by `sep`. A
/// tab separator keeps the empty parts too, so that columns line up.
fn join(out: &mut Vec<u8>, sep: &[u8], parts: &[&[u8]]) {
    for p in parts {
        if !p.is_empty() || sep == b"\t" {
            out.extend_from_slice(sep);
        }
        out.extend_from_slice(p);
    }
}

fn form_names(f: Form) -> [&'static [u8]; 8] {
    [
        tense_name(f),
        mood_name(f),
        voice_name(f),
        gender_name(f),
        case_name(f),
        degree_name(f),
        person_name(f),
        number_name(f),
    ]
}

impl Keys {
    /// Describe a form in keys that [`Keys::scan`] reads back.
    pub fn describe(&self, info: &Info, sep: &[u8], pretty: bool) -> Vec<u8> {
        let mut out = Vec::new();
        join(
            &mut out,
            sep,
            &[
                self.stemtype_name(info.stemtype),
                self.derivtype_name(info.derivtype),
            ],
        );
        join(&mut out, sep, &form_names(info.form));
        join(
            &mut out,
            sep,
            &[
                &dialect_names(info.dialect, sep),
                &region_names(info.region, sep),
                &self.domain_names(info, sep),
                &flag_names(info.flags, sep, pretty),
            ],
        );
        out
    }

    /// Describe a form as in the analyzer's output: inflection, dialect, flags
    /// and stem type in tab-separated columns.
    pub fn describe_columns(&self, info: &Info, sep: &[u8], pretty: bool) -> Vec<u8> {
        let mut out = Vec::new();
        join(&mut out, sep, &form_names(info.form));
        out.push(b'\t');
        out.extend(dialect_names(info.dialect, sep));
        join(
            &mut out,
            sep,
            &[
                &region_names(info.region, sep),
                &self.domain_names(info, sep),
            ],
        );
        out.push(b'\t');
        out.extend(flag_names(info.flags, sep, pretty));
        out.push(b'\t');
        out.extend_from_slice(self.stemtype_name(info.stemtype));
        let deriv = self.derivtype_name(info.derivtype);
        if !deriv.is_empty() {
            out.push(b',');
            out.extend_from_slice(deriv);
        }
        out
    }
}
