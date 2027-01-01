//! Numeric codes shared by the tables, the compiled ending files and the code.

/// Dialects, as a bit set; 0 means "any dialect".
pub mod dialect {
    pub const ATTIC: i16 = 0o2;
    pub const IONIC: i16 = 0o10;
    pub const AEOLIC: i16 = 0o20;
    pub const LESBIAN: i16 = 0o40;
    pub const HOMERIC: i16 = 0o100;
    pub const DORIC: i16 = 0o200;
    pub const PARADIGM: i16 = 0o400;
    pub const ALL_DIAL: i16 = 0;
    pub const RHO_ETA_DIAL: i16 = EPIC | IONIC;
    pub const RHO_ALPHA_DIAL: i16 = ATTIC | DORIC | AEOLIC;
    pub const NON_HOMERIC_EPIC: i16 = 0o2000;
    pub const EPIC: i16 = NON_HOMERIC_EPIC | HOMERIC;
    pub const HERODOT: i16 = IONIC;
    pub const PROSE: i16 = 0o4000;
}

/// Regions, as a bit set; 0 means "anywhere".
pub mod region {
    pub const PHOCIS: u32 = 0o1;
    pub const LOCRIS: u32 = 0o2;
    pub const ELIS: u32 = 0o4;
    pub const LACONIA: u32 = 0o20;
    pub const HERACLEA: u32 = 0o40;
    pub const MEGARID: u32 = 0o100;
    pub const ARGOLID: u32 = 0o200;
    pub const RHODES: u32 = 0o400;
    pub const COS: u32 = 0o1000;
    pub const THERA: u32 = 0o2000;
    pub const CYRENE: u32 = 0o4000;
    pub const CRETE: u32 = 0o10000;
    pub const ARCADIA: u32 = 0o20000;
    pub const CYPRUS: u32 = 0o40000;
    pub const BOEOTIA: u32 = 0o100000;
}

/// Stem types: a number for the paradigm in the low bits, its class above.
pub mod stemtype {
    pub const LEMMA: u32 = 0o1;
    pub const PRES_PPART: u32 = 0o2;
    pub const FUT_PPART: u32 = 0o3;
    pub const AOR_PPART: u32 = 0o4;
    pub const PERFA_PPART: u32 = 0o5;
    pub const PERFP_PPART: u32 = 0o6;
    pub const AORP_PPART: u32 = 0o7;
    pub const FUTP_PPART: u32 = 0o10;
    pub const IRREG_INDECL: u32 = 0o11;
    pub const IRREG_VERB: u32 = 0o12;
    pub const INDECL: u32 = 0o4000;
    pub const DECL1: u32 = 0o100;
    pub const DECL2: u32 = 0o200;
    pub const DECL3: u32 = 0o400;
    pub const DECL4: u32 = 0o1000;
    pub const DECL5: u32 = 0o2000;
    pub const ADJSTEM: u32 = 0o4000;
    pub const NOUNSTEM: u32 = 0o10000;
    pub const CONNECTIVE: u32 = 0o40001;
    pub const EXPLETIVE: u32 = 0o40002;
    pub const NUMERAL: u32 = 0o40003;
    pub const PREPOSITION: u32 = 0o40004;
    pub const ARTICLE: u32 = 0o40005;
    pub const PRONOUN: u32 = 0o40006;
    pub const INDEF_PRON: u32 = 0o40007;
    pub const PERS_PRON: u32 = 0o40010;
    pub const REL_PRON: u32 = 0o40011;
    pub const INDEF_REL_PRON: u32 = 0o40012;
    pub const PARTICLE: u32 = 0o40013;
    pub const CONJUNCT: u32 = 0o40014;
    pub const ADVERB: u32 = 0o40005;
    pub const VERBSTEM: u32 = 0o1000000;
    pub const REG_DERIV: u32 = 0o2000000;
    pub const PRIM_DERIV: u32 = 0o4000000;
    pub const PRIM_CONJ: u32 = PRIM_DERIV | VERBSTEM;
    pub const REG_CONJ: u32 = REG_DERIV | VERBSTEM;
    pub const STEMTYPE: u32 = VERBSTEM | DECL1 | DECL2 | DECL3 | DECL4 | DECL5 | NOUNSTEM | ADJSTEM;
    pub const PPARTMASK: u32 = 0o70000000;
    pub const PP_PR: u32 = 0o10000000;
    pub const PP_FU: u32 = 0o20000000;
    pub const PP_AO: u32 = 0o30000000;
    pub const PP_PF: u32 = 0o40000000;
    pub const PP_PP: u32 = 0o50000000;
    pub const PP_AP: u32 = 0o60000000;
    pub const PP_FP: u32 = 0o70000000;
    pub const PP_VA: u32 = ADJSTEM;
    pub const PP_VN: u32 = NOUNSTEM;
    pub const PP_SU: u32 = 0o60000000;
}

/// Morphological flags, numbered from 1.
pub mod flag {
    pub const SYLL_AUGMENT: u8 = 1;
    pub const COMP_ONLY: u8 = 2;
    pub const ENCLITIC: u8 = 3;
    pub const ITERATIVE: u8 = 4;
    pub const SUFF_ACC: u8 = 5;
    pub const STEM_ACC: u8 = 6;
    pub const CONTRACTED: u8 = 7;
    pub const PERS_NAME: u8 = 8;
    pub const ANT_ACC: u8 = 9;
    pub const IRREG_SUPERL: u8 = 10;
    pub const IRREG_COMP: u8 = 11;
    pub const NO_COMP: u8 = 12;
    pub const SHORT_PEN: u8 = 13;
    pub const LONG_PEN: u8 = 14;
    pub const REC_ACC: u8 = 15;
    pub const ACCENT_OPTIONAL: u8 = 16;
    pub const NEEDS_ACCENT: u8 = 17;
    pub const R_E_I_ALPHA: u8 = 18;
    pub const NOT_IN_COMPOSITION: u8 = 19;
    pub const HAS_PREVERB: u8 = 20;
    pub const UNAUGMENTED: u8 = 21;
    pub const DISSIMILATION: u8 = 22;
    pub const PROCLITIC: u8 = 23;
    pub const APOCOPE: u8 = 24;
    pub const IRREGFORM: u8 = 25;
    pub const HAS_AUGMENT: u8 = 26;
    pub const QUANT_METATHESIS: u8 = 27;
    pub const NU_MOVABLE: u8 = 28;
    pub const INTERV_S_TO_H: u8 = 29;
    pub const PREVB_AUGMENT: u8 = 30;
    pub const POETIC: u8 = 31;
    pub const UNCONTR_STEM: u8 = 32;
    pub const METATHESIS: u8 = 33;
    pub const ELIDE_PREVERB: u8 = 34;
    pub const INDECLFORM: u8 = 35;
    pub const ROOT_PREVERB: u8 = 36;
    pub const DIMINUTIVE: u8 = 37;
    pub const LATE: u8 = 38;
    pub const RARE: u8 = 39;
    pub const RAW_PREVERB: u8 = 40;
    pub const EARLY: u8 = 41;
    pub const SHORT_SUBJ: u8 = 42;
    pub const UNASP_PREVERB: u8 = 43;
    pub const REDUPL: u8 = 44;
    pub const UNCONTR_END: u8 = 45;
    pub const IS_DERIV: u8 = 46;
    pub const ATTIC_REDUPL: u8 = 47;
    pub const NO_REDUPL: u8 = 48;
    pub const N_INFIX: u8 = 49;
    pub const SYNCOPE: u8 = 50;
    pub const IMPERSONAL: u8 = 51;
    pub const NEEDS_RBREATH: u8 = 52;
    pub const NO_CIRCUMFLEX: u8 = 53;
    pub const CAUSAL: u8 = 54;
    pub const INTRANS: u8 = 55;
    pub const TMESIS: u8 = 56;
    pub const RAW_SONANT: u8 = 57;
    pub const PRODELISION: u8 = 58;
    pub const FREQUENTAT: u8 = 59;
    pub const LATER: u8 = 60;
    pub const DOUBLE_AUGMENT: u8 = 61;
    pub const DOUBLE_REDUPL: u8 = 62;
    pub const DESIDERATIVE: u8 = 63;
    pub const PRES_REDUPL: u8 = 64;
    pub const ENDS_IN_DIGAMMA: u8 = 65;
    pub const GEOG_NAME: u8 = 66;
    pub const DOUBLED_CONS: u8 = 67;
    pub const IOTA_INTENS: u8 = 68;
    pub const LOST_ACC: u8 = 69;
    pub const SIG_TO_CI: u8 = 70;
    pub const SHORT_EIS: u8 = 71;
    pub const PROS_TO_POTI: u8 = 72;
    pub const META_TO_PEDA: u8 = 73;
    pub const PROS_TO_PROTI: u8 = 74;
    pub const UPO_TO_UPAI: u8 = 75;
    pub const PARA_TO_PARAI: u8 = 76;
    pub const UPER_TO_UPEIR: u8 = 77;
    pub const EN_TO_ENI: u8 = 78;
    pub const A_PRIV: u8 = 79;
    pub const A_COPUL: u8 = 80;
    pub const METRICAL_LONG: u8 = 81;
    pub const D_PREVB: u8 = 82;
    pub const T_PREVB: u8 = 83;
    pub const GROUP_NAME: u8 = 110;
}
