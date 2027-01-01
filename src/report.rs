//! Writing out analyses.

use crate::form::*;
use crate::greek::{compare_bytes, Lang};
use crate::keys::*;
use crate::library::Library;
use crate::sort::qsort;
use crate::text::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Format {
    /// The word, and its analyses in `<NL>` elements on the next line.
    Perseus,
    /// One line per analysis.
    Lexicon,
    /// The pieces of each analysis, each described on a line of its own.
    Database,
    /// The same with a summary line, but without empty pieces.
    Pieces,
    /// The ending of each analysis.
    Endings,
    /// The lemmas only.
    Lemmas,
}

/// Analyses whose lemma is spelled `preverb-verb` were put together by rule.
/// They are left out if there are others.
pub fn preferred(found: &[GkWord]) -> Vec<&GkWord> {
    let is_compound = |a: &GkWord| a.lemma.contains(&b'-');
    let all = found.iter().all(is_compound);
    found.iter().filter(|a| all || !is_compound(a)).collect()
}

fn part_of_speech(a: &GkWord, lang: Lang) -> &'static [u8] {
    if a.is_participle() {
        b"P "
    } else if a.is_nominal() || a.is_adjectival() {
        if a.lemma.at(0).is_ascii_uppercase() && lang.is_greek() {
            b"E "
        } else {
            b"N "
        }
    } else if a.is_verbal() {
        b"V "
    } else {
        b"I "
    }
}

/// Format the analyses of `word`, sorted by lemma.
pub fn format(lib: &Library, word: &[u8], found: &mut [GkWord], format: Format) -> Vec<u8> {
    qsort(found, &mut |a, b| compare_bytes(&a.lemma, &b.lemma));
    let keys = &lib.keys;
    let columns = |info: &Info| keys.describe_columns(info, b" ", true);
    let line = |info: &Info| keys.describe(info, b" ", true);
    // Tab-separated columns with the empty ones left out, except that a space
    // remains if the last is empty.
    let columns_collapsed = |info: &Info| {
        let mut s = keys.describe(info, b"\t", true);
        s.dedup_by(|a, b| is_space(*a) && is_space(*b));
        s.iter_mut()
            .filter(|c| is_space(**c))
            .for_each(|c| *c = b' ');
        s
    };
    let mut out: Vec<u8> = Vec::new();
    let mut put = |parts: &[&[u8]]| {
        for p in parts {
            out.extend_from_slice(p);
        }
    };
    match format {
        Format::Perseus => {
            put(&[word, b"\n"]);
            for a in preferred(found) {
                put(&[b"<NL>", part_of_speech(a, lib.lang)]);
                if a.raw_word != a.work_word {
                    put(&[&a.work_word, b","]);
                }
                put(&[&a.lemma, b" ", &columns(&a.info), b"</NL>"]);
            }
            put(&[b"\n"]);
        }
        Format::Lemmas => {
            put(&[b"form:", word, b"\n"]);
            let mut last = Word::new();
            for a in preferred(found) {
                if a.lemma != last {
                    put(&[&a.lemma, b"\n"]);
                    last = a.lemma;
                }
            }
        }
        Format::Lexicon => {
            for a in found.iter() {
                put(&[&a.raw_word]);
                if a.raw_word != a.work_word {
                    put(&[b" ", &a.work_word]);
                }
                put(&[b" "]);
                if !a.preverb.text.is_empty() {
                    put(&[&a.preverb.text, b"-"]);
                }
                put(&[&a.lemma, b"\t", &line(&a.info), b"\t", &a.crasis, b"\t\n"]);
            }
        }
        Format::Database => {
            for a in found.iter() {
                put(&[
                    b"\n:raw ",
                    &a.raw_word,
                    b"\n\n:workw ",
                    &a.work_word,
                    b"\n:lem ",
                    &a.lemma,
                    b"\n",
                ]);
                for (name, p) in [
                    (b":prvb " as &[u8], &a.preverb),
                    (b":aug1 ", &a.augment),
                    (b":stem ", &a.stem),
                    (b":suff ", &a.suffix),
                    (b":end ", &a.ending),
                ] {
                    put(&[name, &p.text, b"\t", &columns(&p.info), b"\n"]);
                }
            }
        }
        Format::Pieces => {
            for (i, a) in found.iter().enumerate() {
                put(&[
                    b":summ ",
                    (i + 1).to_string().as_bytes(),
                    b" ",
                    &a.raw_word,
                    b" ",
                ]);
                for p in [&a.preverb.text, &a.augment.text] {
                    if !p.is_empty() {
                        put(&[p, b"-"]);
                    }
                }
                put(&[&a.stem.text, b"-", &a.ending.text, b" ", &a.lemma, b" "]);
                put(&[&line(&a.info), b"\n"]);
                let ending = Piece {
                    info: Info {
                        form: Form::default(),
                        ..a.ending.info
                    },
                    ..a.ending
                };
                for (name, p) in [
                    (b":pvb" as &[u8], &a.preverb),
                    (b":aug", &a.augment),
                    (b":stem", &a.stem),
                    (b":end", &ending),
                ] {
                    if !p.text.is_empty() {
                        put(&[
                            name,
                            b"\t",
                            &p.text,
                            b"\t",
                            &columns_collapsed(&p.info),
                            b"\n",
                        ]);
                    }
                }
                if !a.crasis.is_empty() {
                    put(&[b":crasis ", &a.crasis, b"\n"]);
                }
                put(&[b"\n"]);
            }
        }
        Format::Endings => {
            let count = found.len().to_string();
            for a in found.iter() {
                let f = a.form;
                let names = [
                    tense_name(f),
                    mood_name(f),
                    voice_name(f),
                    person_name(f),
                    number_name(f),
                    gender_name(f),
                    case_name(f),
                    degree_name(f),
                ];
                let names: Vec<&[u8]> = names.into_iter().filter(|n| !n.is_empty()).collect();
                put(&[keys.stemtype_name(a.stemtype), b" ", &a.ending.text, b" "]);
                put(&[
                    &names.join(&b'.'),
                    b" ",
                    &a.work_word,
                    b" ",
                    count.as_bytes(),
                ]);
                if a.work_word != a.raw_word {
                    put(&[b" ", &a.raw_word]);
                }
                put(&[b"\n"]);
            }
        }
    }
    out
}
