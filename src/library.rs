//! A stem library: the rule files, ending tables and stem indices of one
//! language, loaded as they are needed.

use crate::form::Piece;
use crate::greek::{compare, Lang};
use crate::index::{LineIndex, StemIndex};
use crate::keys::Keys;
use crate::preverb::{read_rules, Preverbs, Rule};
use crate::{endfile, greek};
use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;

pub struct Library {
    pub lang: Lang,
    pub keys: Keys,
    dir: PathBuf,
    /// The files of a library that is held in memory, instead of in `dir`.
    memory: Option<HashMap<String, Vec<u8>>>,
    vowel_rules: OnceCell<Vec<Rule>>,
    consonant_rules: OnceCell<Vec<Rule>>,
    preverbs: OnceCell<Preverbs>,
    endings: RefCell<HashMap<u32, Rc<Vec<Piece>>>>,
    noun_endings: OnceCell<LineIndex>,
    verb_endings: OnceCell<LineIndex>,
    deriv_endings: OnceCell<LineIndex>,
    verb_stems: OnceCell<LineIndex>,
    compound_verbs: OnceCell<LineIndex>,
    noun_stems: OnceCell<StemIndex>,
}

fn with_path(path: &Path) -> impl FnOnce(io::Error) -> io::Error + '_ {
    move |e| io::Error::new(e.kind(), format!("{}: {e}", path.display()))
}

pub fn read_file(path: &Path) -> io::Result<Vec<u8>> {
    std::fs::read(path).map_err(with_path(path))
}

pub fn write_file(path: &Path, data: &[u8]) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(with_path(dir))?;
    }
    std::fs::write(path, data).map_err(with_path(path))
}

impl Library {
    /// Open the library for `lang` under `root`, the directory that `MORPHLIB`
    /// names.
    pub fn open(root: &Path, lang: Lang) -> io::Result<Library> {
        let dir = root.join(match lang {
            Lang::Greek => "Greek",
            Lang::Latin => "Latin",
            Lang::Italian => "Italian",
        });
        Library::new(lang, dir, None)
    }

    /// A library made of the given files, which are named like those on disk.
    pub fn in_memory(lang: Lang, files: HashMap<String, Vec<u8>>) -> io::Result<Library> {
        Library::new(lang, PathBuf::new(), Some(files))
    }

    fn new(
        lang: Lang,
        dir: PathBuf,
        memory: Option<HashMap<String, Vec<u8>>>,
    ) -> io::Result<Library> {
        let mut lib = Library {
            lang,
            keys: Keys::new(b"", b"", b""),
            dir,
            memory,
            vowel_rules: OnceCell::new(),
            consonant_rules: OnceCell::new(),
            preverbs: OnceCell::new(),
            endings: RefCell::default(),
            noun_endings: OnceCell::new(),
            verb_endings: OnceCell::new(),
            deriv_endings: OnceCell::new(),
            verb_stems: OnceCell::new(),
            compound_verbs: OnceCell::new(),
            noun_stems: OnceCell::new(),
        };
        let rules = |name: &str| lib.read(&format!("rule_files/{name}"));
        let keys = Keys::new(
            &rules("stemtypes.table")?,
            &rules("derivtypes.table")?,
            &rules("domainlist.table")?,
        );
        lib.keys = keys;
        Ok(lib)
    }

    /// Add a file to a library that is held in memory.
    pub fn add_file(&mut self, name: &str, data: Vec<u8>) {
        self.memory
            .get_or_insert_with(HashMap::new)
            .insert(name.into(), data);
    }

    /// Provide the endings of a stem type.
    pub fn set_endings(&self, stemtype: u32, mut list: Vec<Piece>) {
        for e in &mut list {
            e.stemtype = stemtype;
        }
        self.endings.borrow_mut().insert(stemtype, Rc::new(list));
    }

    /// Provide the indices of stems, which replace those loaded before.
    pub fn set_stems(&mut self, nouns: Vec<u8>, verbs: Vec<u8>) {
        self.noun_stems = OnceCell::from(StemIndex::build(nouns));
        self.verb_stems = OnceCell::from(LineIndex::new(verbs));
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }

    pub fn read(&self, name: &str) -> io::Result<Vec<u8>> {
        match &self.memory {
            Some(files) => files
                .get(name)
                .cloned()
                .ok_or(io::ErrorKind::NotFound.into()),
            None => read_file(&self.path(name)),
        }
    }

    /// Read a file the library can do without, with a warning if it is not
    /// there.
    fn read_or_warn(&self, name: &str) -> Vec<u8> {
        self.read(name).unwrap_or_else(|e| {
            eprintln!("morpheus: {e}");
            Vec::new()
        })
    }

    fn rules(&self, name: &str, vowels: bool) -> Vec<Rule> {
        read_rules(&self.read_or_warn(name), &self.keys, vowels)
    }

    pub fn vowel_rules(&self) -> &[Rule] {
        self.vowel_rules
            .get_or_init(|| self.rules("rule_files/vowcontr.table", true))
    }

    pub fn consonant_rules(&self) -> &[Rule] {
        self.consonant_rules
            .get_or_init(|| self.rules("rule_files/conseuph.table", true))
    }

    pub fn preverbs(&self) -> &Preverbs {
        self.preverbs.get_or_init(|| {
            Preverbs::new(
                self.lang,
                self.rules("rule_files/raw_preverbs.table", false),
            )
        })
    }

    /// All endings of a stem type.
    pub fn endings(&self, stemtype: u32) -> Rc<Vec<Piece>> {
        if let Some(e) = self.endings.borrow().get(&stemtype) {
            return e.clone();
        }
        let name = String::from_utf8_lossy(self.keys.stemtype_name(stemtype)).into_owned();
        let mut list = self
            .read(&format!("endtables/out/{name}.out"))
            .and_then(|d| endfile::decode(&d))
            .unwrap_or_else(|e| {
                eprintln!("morpheus: no endings for {name}: {e}");
                Vec::new()
            });
        for e in &mut list {
            e.stemtype = stemtype;
        }
        let list = Rc::new(list);
        self.endings.borrow_mut().insert(stemtype, list.clone());
        list
    }

    fn line_index<'a>(&self, cell: &'a OnceCell<LineIndex>, name: &str) -> &'a LineIndex {
        cell.get_or_init(|| LineIndex::new(self.read_or_warn(name)))
    }

    /// The stem types that have the nominal ending `s`.
    pub fn noun_ending(&self, s: &[u8]) -> Option<&[u8]> {
        let mut bare = s.into();
        greek::strip_quantity(&mut bare);
        self.line_index(&self.noun_endings, "endtables/indices/nendind")
            .find(&bare, compare)
    }

    pub fn verb_ending(&self, s: &[u8]) -> Option<&[u8]> {
        self.line_index(&self.verb_endings, "endtables/indices/vbendind")
            .find(s, compare)
    }

    /// The derivational suffixes spelled `s`.
    pub fn deriv_ending(&self, s: &[u8]) -> Option<&[u8]> {
        self.line_index(&self.deriv_endings, "derivs/indices/derivind")
            .find(s, compare)
    }

    pub fn verb_stem(&self, s: &[u8]) -> Option<&[u8]> {
        self.line_index(&self.verb_stems, "steminds/vbind")
            .find(s, compare)
    }

    /// Provide the list of compound verbs.
    pub fn set_compounds(&mut self, lines: Vec<u8>) {
        self.compound_verbs = OnceCell::from(LineIndex::new(lines));
    }

    /// The lemma of a compound verb such as `a)na/-lu/w`, if it is listed.
    pub fn compound_verb(&self, s: &[u8]) -> Option<&[u8]> {
        let mut bare = s.into();
        greek::strip_quantity(&mut bare);
        let index = self
            .compound_verbs
            .get_or_init(|| LineIndex::new(self.read("stemsrc/vbs.cmp.ml").unwrap_or_default()));
        index.find(&bare, greek::compare_bytes)
    }

    pub fn noun_stems(&self) -> &StemIndex {
        self.noun_stems.get_or_init(|| {
            StemIndex::new(
                self.read_or_warn("steminds/nomind"),
                &self.read_or_warn("steminds/nomind.lindex"),
            )
        })
    }
}
