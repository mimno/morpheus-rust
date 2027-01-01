//! Compiling the tables of endings.
//!
//! A source line gives an ending and its keys. `stem@table` stands for all the
//! endings in a basic table attached to `stem`. Each ending is accented and put
//! through the contraction rules, so that one line can yield many endings.

use crate::consts::{dialect::*, flag::*, stemtype::*};
use crate::endfile;
use crate::form::*;
use crate::greek::*;
use crate::index::{bare_ending, group_lines};
use crate::keys::{Keys, Target};
use crate::library::{write_file, Library};
use crate::sort::qsort;
use crate::text::*;
use std::io;

/// A line buffer in the original program.
const LINE: usize = 1024;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Table {
    /// Endings of nouns, adjectives or verbs, in `endtables`.
    Inflection,
    /// Suffixes that derive verb stems, in `derivs`.
    Derivation,
}

impl Table {
    fn dir(self) -> &'static str {
        match self {
            Table::Inflection => "endtables",
            Table::Derivation => "derivs",
        }
    }
}

/// Which stem types to work on.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Group {
    Nominal,
    Verbal,
}

impl Group {
    /// The file with the index of the endings of this group.
    pub fn index(self) -> &'static str {
        match self {
            Group::Nominal => "endtables/indices/nendind",
            Group::Verbal => "endtables/indices/vbendind",
        }
    }

    pub fn mask(self) -> u32 {
        match self {
            Group::Nominal => NOUNSTEM | ADJSTEM,
            Group::Verbal => PPARTMASK,
        }
    }
}

/// Compiles one table after another.
pub struct Compiler<'a> {
    lib: &'a Library,
    out: Vec<Piece>,
    /// Width of the text field: the longest ending so far in any table.
    width: usize,
}

impl<'a> Compiler<'a> {
    pub fn new(lib: &'a Library) -> Self {
        Compiler {
            lib,
            out: Vec::new(),
            width: 0,
        }
    }

    /// Generate all the endings that a source line stands for. `table_keys`
    /// apply to every line of the table.
    fn add_line(&mut self, line: &[u8], table_keys: &[u8]) {
        let mut have = Piece::default();
        let mut avoid = Piece::default();
        let mut word = GkWord::default();
        let (text, keys) = split_key(line).unwrap_or_default();
        for k in [table_keys, keys] {
            let (have, avoid) = (&mut have.info, &mut avoid.info);
            self.lib
                .keys
                .scan(k, &mut word, Target::Separate(have), Some(avoid));
        }
        have.text = text.into();
        self.add(have, &avoid);
    }

    fn add(&mut self, mut have: Piece, avoid: &Piece) {
        if let Some(p) = have.text.iter().position(|&c| c == b'@') {
            self.add_basic_table(&have, avoid, p);
            return;
        }
        let lib = self.lib;
        self.finish(&mut have);
        if let Some(alpha) = eta_to_alpha(&mut have) {
            self.add(alpha, &Piece::default());
        }
        let changed = lib.euphonies(&have, avoid.dialect);
        if !changed.is_empty() {
            self.add_all(&changed);
            return;
        }
        if !have.has(CONTRACTED) {
            let contracted = lib.contractions(&have, avoid.dialect);
            if !contracted.is_empty() {
                self.add_all(&contracted);
                return;
            }
        }
        if lib.lang.is_greek() && takes_nu_movable(&have) {
            let mut with_nu = have;
            with_nu.text.push(b'n');
            with_nu.flags.add(NU_MOVABLE);
            self.add(with_nu, &Piece::default());
        }
        if dissimilate(&mut have.text) {
            have.flags.add(DISSIMILATION);
        }
        self.store(have);
    }

    fn add_all(&mut self, forms: &[Piece]) {
        for f in forms.iter().take_while(|f| !f.text.is_empty()) {
            self.add(*f, &Piece::default());
        }
    }

    /// Attach the endings of the table named after the `@` at `at`.
    fn add_basic_table(&mut self, have: &Piece, avoid: &Piece, at: usize) {
        let name = String::from_utf8_lossy(&have.text[at + 1..]).into_owned();
        let data = match self.lib.read(&format!("endtables/basics/{name}.end")) {
            Ok(d) => d,
            Err(e) => return eprintln!("morpheus: {e}"),
        };
        for (_, line) in lines(&data, LINE) {
            if is_blank(line) || line[0] == b'#' {
                continue;
            }
            let (mut have, mut avoid) = (*have, *avoid);
            let (ending, keys) = split_key(line).unwrap_or_default();
            if self.lib.merge_keys(keys, &mut have, &mut avoid, false) {
                have.text.truncate(at);
                join_basic(&mut have.text, ending.into(), self.lib.lang);
                self.add(have, &avoid);
            }
        }
    }

    /// Accent an ending that has all its letters.
    fn finish(&self, e: &mut Piece) {
        let free = !e.has(NEEDS_ACCENT) && !e.has(SUFF_ACC) && !e.has(HAS_AUGMENT);
        if free && syllables(&e.text) < 3 {
            e.flags.add(ACCENT_OPTIONAL);
        }
        if e.text.at(0) == b'*' {
            e.flags.remove(ACCENT_OPTIONAL);
        } else if !e.has(IS_DERIV) {
            self.lib.accent_ending(e);
            if e.text.at(0) == b'*' {
                e.flags.remove(ACCENT_OPTIONAL);
            }
        }
        if e.has(INDECLFORM) && self.lib.lang.is_greek() {
            let rough = e.has(NEEDS_RBREATH);
            e.flags.remove(NEEDS_RBREATH);
            if is_vowel(e.text.at(0)) && breathing(&e.text).is_none() {
                add_breath(&mut e.text, if rough { ROUGH } else { SMOOTH });
            }
        }
    }

    fn store(&mut self, mut e: Piece) {
        self.width = self.width.max(e.text.len() + 1);
        if e.text.at(0) != b'*' {
            strip_zero_ending(&mut e.text);
        }
        hyphens_to_diaereses(&mut e.text);
        e.text.retain(|c| c != b'!');
        self.out.push(e);
    }

    /// Compile one source table, writing a binary and a readable version.
    fn compile(&mut self, name: &str, table: Table) -> io::Result<()> {
        let dir = table.dir();
        let (ext, keys) = match table {
            Table::Inflection => ("end", name.to_string()),
            Table::Derivation => ("deriv", format!("{name} is_deriv")),
        };
        let source = self.lib.read(&format!("{dir}/source/{name}.{ext}"))?;
        self.out.clear();
        for (_, line) in lines(&source, LINE) {
            if !is_blank(line) && line[0] != b'#' {
                self.add_line(line, keys.as_bytes());
            }
        }
        if table == Table::Inflection {
            qsort(&mut self.out, &mut |a, b| compare_letters(&a.text, &b.text));
        }
        let mut compiled = self.out.clone();
        for e in &mut compiled {
            e.flags.remove(IS_DERIV);
        }
        let data = endfile::encode(&compiled, self.width);
        write_file(&self.lib.path(&format!("{dir}/out/{name}.out")), &data)?;
        write_file(
            &self.lib.path(&format!("{dir}/ascii/{name}.asc")),
            &self.listing(table),
        )
    }

    /// The endings compiled last, in readable form and paradigm order.
    fn listing(&mut self, table: Table) -> Vec<u8> {
        if table == Table::Inflection {
            qsort(&mut self.out, &mut |a, b| compare_info(a, b));
        }
        let mut text = Vec::new();
        for e in &self.out {
            self.print(e, &mut text);
        }
        text
    }

    fn print(&self, e: &Piece, text: &mut Vec<u8>) {
        let mut info = e.info;
        let indeclinable = info.has(INDECLFORM);
        if indeclinable || info.has(IS_DERIV) {
            info.flags.remove(IS_DERIV);
            info.flags.remove(INDECLFORM);
            if indeclinable {
                text.extend_from_slice(if info.is_verbal() { b":vb:" } else { b":wd:" });
            }
            text.extend_from_slice(&e.text);
            text.extend_from_slice(b"  ");
        } else if self.lib.lang.is_greek() {
            text.extend_from_slice(b"<G>");
            text.extend_from_slice(&e.text);
            text.extend_from_slice(b"</G>");
        } else {
            text.extend_from_slice(&e.text);
        }
        text.extend(self.lib.keys.describe(&info, b" ", false));
        text.push(b'\n');
    }
}

/// Is this a form that can add a movable nu?
pub fn takes_nu_movable(e: &Piece) -> bool {
    [b"si", b"ci", b"yi"].iter().any(|s| ends_in(&e.text, *s))
        || (e.form.person == PERS3 && ends_in(&e.text, b"e"))
}

/// The Attic form of an ending with eta after r, e or i, or in first place
/// where it could follow one of them.
fn eta_to_alpha(e: &mut Piece) -> Option<Piece> {
    let declined = e.stemtype & (DECL1 | DECL2) != 0 || e.form.degree != 0 || e.is_participle();
    if let Some(rest) = e.text.strip_prefix(b"h") {
        if !e.has(INDECLFORM)
            && (declined || e.has(IS_DERIV))
            && and_dialect(e.dialect, RHO_ALPHA_DIAL).is_some()
        {
            let mut alpha = *e;
            alpha.text = b"a_".into();
            alpha.text.cat(rest);
            alpha.flags.add(R_E_I_ALPHA);
            alpha.dialect = ATTIC;
            return Some(alpha);
        }
    }
    if !declined || e.dialect == RHO_ETA_DIAL {
        return None;
    }
    for eta in [&b"rh"[..], b"ih", b"i!h", b"i_h", b"i/h", b"i_/h", b"e/-h"] {
        let Some(p) = find(eta, &e.text) else {
            continue;
        };
        let rest = &e.text[p + eta.len()..];
        let mut alpha = *e;
        alpha.text.truncate(p + eta.len() - 1);
        alpha.text.push(b'a');
        if !(eta == b"i!h" && rest.at(0) == CIRCUMFLEX) {
            alpha.text.push(LONG_MARK);
        }
        alpha.text.cat(rest);
        alpha.dialect = ATTIC;
        e.dialect &= !ATTIC;
        return Some(alpha);
    }
    None
}

/// Append an ending from a basic table. A long mark at its start lengthens the
/// vowel before it.
fn join_basic(stem: &mut Word, mut ending: Word, lang: Lang) {
    if lang.is_greek() && ending.at(0) == LONG_MARK {
        let last = stem.from_end(1);
        if is_breath(last) {
            // The mark goes before the breathing.
            ending[0] = last;
            let long = match stem.from_end(2) {
                b'e' => b'i',
                b'o' => b'u',
                _ => LONG_MARK,
            };
            stem.set_last(1, long);
        } else if last == b'e' {
            ending[0] = b'i';
        } else if last == b'o' {
            ending[0] = b'u';
        }
    }
    let mut i = 0;
    while i < stem.len() {
        if is_long_vowel(stem[i]) && stem.at(i + 1) == LONG_MARK {
            stem.remove(i + 1);
        }
        i += 1;
    }
    if is_long_vowel(stem.from_end(1)) && ending.at(0) == LONG_MARK {
        ending.remove(0);
    }
    stem.cat(&ending);
}

/// A hyphen separates vowels that are not a diphthong.
fn hyphens_to_diaereses(w: &mut Word) {
    let mut i = 0;
    while i < w.len() {
        if w[i] == b'-' {
            w.remove(i);
            if is_diphthong(w, i) {
                w.insert(i + 1, DIAERESIS);
            }
        }
        i += 1;
    }
}

/// The names of the stem types of a group.
pub fn table_names(lib: &Library, group: Group) -> Vec<String> {
    let wanted = lib
        .keys
        .stemtypes
        .iter()
        .filter(|k| k.value & group.mask() != 0);
    wanted
        .map(|k| String::from_utf8_lossy(&k.name).into_owned())
        .collect()
}

/// Compile all tables of endings of a group of stem types.
pub fn compile_endings(lib: &Library, group: Group) -> io::Result<()> {
    compile_tables(lib, &table_names(lib, group), Table::Inflection)
}

/// Compile all tables of derivational suffixes.
pub fn compile_derivations(lib: &Library) -> io::Result<()> {
    compile_tables(lib, &derivation_names(lib)?, Table::Derivation)
}

fn compile_tables(lib: &Library, names: &[String], table: Table) -> io::Result<()> {
    let mut compiler = Compiler::new(lib);
    for name in names {
        match compiler.compile(name, table) {
            // Not every stem type has endings.
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            r => r?,
        }
    }
    Ok(())
}

fn derivation_names(lib: &Library) -> io::Result<Vec<String>> {
    let data = lib.read("rule_files/derivtypes.table")?;
    let names = table_lines(&data).filter(|l| l[0].is_ascii_alphabetic());
    Ok(names
        .filter_map(split_key)
        .map(|(n, _)| String::from_utf8_lossy(n).into_owned())
        .collect())
}

/// Index the compiled endings of a group of stem types by their spelling.
pub fn index_endings(lib: &Library, group: Group) -> io::Result<()> {
    let tables = table_names(lib, group);
    let tables = tables
        .iter()
        .map(|name| read_table(lib, Table::Inflection, name));
    write_file(&lib.path(group.index()), &ending_index(&lib.keys, tables))
}

/// The index of the endings in `tables`.
pub fn ending_index(keys: &Keys, tables: impl Iterator<Item = Vec<Piece>>) -> Vec<u8> {
    let mut entries = Vec::new();
    for e in tables.flatten() {
        if let Some(bare) = bare_ending(&e.text) {
            entries.push([&bare[..], b"\t", keys.stemtype_name(e.stemtype)].concat());
        }
    }
    group_lines(entries, true)
}

/// Index the suffixes that form regular verbs.
pub fn index_derivations(lib: &Library) -> io::Result<()> {
    let mut entries = Vec::new();
    for name in derivation_names(lib)? {
        let mut info = Info::default();
        lib.keys.scan(
            name.as_bytes(),
            &mut GkWord::default(),
            Target::Separate(&mut info),
            None,
        );
        if info.derivtype & REG_DERIV == 0 {
            continue;
        }
        for e in read_table(lib, Table::Derivation, &name) {
            if let Some(bare) = bare_ending(&e.text) {
                let mut line = bare.to_vec();
                line.push(b'\t');
                if bare != e.text {
                    line.extend_from_slice(&e.text);
                }
                line.extend(lib.keys.describe(&e.info, b":", false));
                entries.push(line);
            }
        }
    }
    write_file(
        &lib.path("derivs/indices/derivind"),
        &group_lines(entries, true),
    )
}

pub fn read_table(lib: &Library, table: Table, name: &str) -> Vec<Piece> {
    let data = lib.read(&format!("{}/out/{name}.out", table.dir()));
    data.and_then(|d| endfile::decode(&d)).unwrap_or_default()
}

/// Expand a file of irregular words: lemma lines are copied, and the others
/// turned into the forms they stand for.
pub fn expand_words(lib: &Library, source: &[u8]) -> Vec<u8> {
    let mut compiler = Compiler::new(lib);
    let mut text = Vec::new();
    let flush = |c: &mut Compiler, text: &mut Vec<u8>| {
        text.extend(c.listing(Table::Inflection));
        c.out.clear();
    };
    for (_, line) in lines(source, LINE) {
        if line.starts_with(b":le:") {
            flush(&mut compiler, &mut text);
            text.push(b'\n');
            text.extend_from_slice(line);
        } else if line[0] == b':' {
            text.extend_from_slice(line);
        } else if !is_blank(line) && line[0] != b'#' {
            compiler.add_line(line, b"indeclform");
        }
    }
    flush(&mut compiler, &mut text);
    text
}
