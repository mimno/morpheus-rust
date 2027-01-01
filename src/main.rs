use morpheus::analyze::{Analyzer, Options};
use morpheus::endings::{self, Group};
use morpheus::greek::{add_breath, strip_breath, Lang, ROUGH, SMOOTH};
use morpheus::library::{write_file, Library};
use morpheus::report::{self, Format};
use morpheus::text::{is_space, Word};
use morpheus::{conjugate, stems};
use std::io::{self, BufRead, BufReader, BufWriter, IsTerminal, Write};
use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "\
Morphological analyzer for Ancient Greek (in beta code) and Latin.

usage: morpheus [options] [FILE...]      analyze words, one per line
       morpheus build [options]          build the indices of the stem library

options:
  -G           Greek (the default)
  -L           Latin
  -I           Italian
  --lib DIR    the stem library (default: $MORPHLIB, or ./stemlib)

analysis:
  -S           also try capitalized words without their capital
  -n           ignore accents and breathings
  -V           only verbs
  -f FORMAT    perseus (default), lexicon, database, pieces, endings, lemmas

build:
  --irregular  expand the irregular words again, rather than use the files
               nom.irreg and vbs.irreg as they are

Analyses are written to standard output; words without any, and a summary, to
standard error.
";

struct Args {
    build: bool,
    lang: Lang,
    lib: PathBuf,
    options: Options,
    format: Format,
    irregular: bool,
    files: Vec<PathBuf>,
}

fn parse_args() -> Result<Option<Args>, String> {
    let lib = std::env::var_os("MORPHLIB").map_or_else(|| "stemlib".into(), PathBuf::from);
    let mut a = Args {
        build: false,
        lang: Lang::Greek,
        lib,
        options: Options::default(),
        format: Format::Perseus,
        irregular: false,
        files: Vec::new(),
    };
    let mut args = std::env::args_os().skip(1).peekable();
    a.build = args.next_if(|s| s == "build").is_some();
    while let Some(arg) = args.next() {
        let text = arg.to_string_lossy();
        let mut value = || args.next().ok_or(format!("{text} needs a value"));
        match &*text {
            "-h" | "--help" => return Ok(None),
            "--lib" => a.lib = value()?.into(),
            "--irregular" if a.build => a.irregular = true,
            "-f" if !a.build => {
                a.format = match &*value()?.to_string_lossy() {
                    "perseus" => Format::Perseus,
                    "lexicon" => Format::Lexicon,
                    "database" => Format::Database,
                    "pieces" => Format::Pieces,
                    "endings" => Format::Endings,
                    "lemmas" => Format::Lemmas,
                    other => return Err(format!("unknown format {other}")),
                }
            }
            s if s.len() > 1 && s.starts_with('-') => {
                for c in s[1..].chars() {
                    match c {
                        'G' => a.lang = Lang::Greek,
                        'L' => a.lang = Lang::Latin,
                        'I' => a.lang = Lang::Italian,
                        'S' if !a.build => a.options.strict_case = false,
                        'n' if !a.build => a.options.ignore_accents = true,
                        'V' if !a.build => a.options.verbs_only = true,
                        _ => return Err(format!("unknown option {s}")),
                    }
                }
            }
            _ if a.build => return Err(format!("unexpected argument {text}")),
            _ => a.files.push(arg.into()),
        }
    }
    Ok(Some(a))
}

/// Rebuild everything that is generated from the source files of a library.
fn build(lib: &Library, irregular: bool) -> io::Result<()> {
    for group in [Group::Nominal, Group::Verbal] {
        endings::compile_endings(lib, group)?;
        endings::index_endings(lib, group)?;
    }
    endings::compile_derivations(lib)?;
    endings::index_derivations(lib)?;
    for name in ["nom", "vbs"] {
        let path = lib.path(&format!("stemsrc/{name}.irreg"));
        let source = format!("stemsrc/irreg.{name}.src");
        if (irregular || !path.exists()) && lib.path(&source).exists() {
            let source = lib.read(&source)?;
            write_file(&path, &endings::expand_words(lib, &source))?;
        }
    }
    stems::index_stems(lib, &stems::noun_source(lib)?, "nomind")?;
    let verbs = conjugate::conjugate(lib, &stems::verb_source(lib)?);
    stems::index_stems(lib, &verbs, "vbind")
}

/// The word on a line: up to the first space, and without a number at the end.
fn word_of(line: &[u8]) -> &[u8] {
    let mut n = line
        .iter()
        .rposition(|&c| !is_space(c))
        .map_or(0, |i| i + 1);
    while n > 1 && line[n - 1].is_ascii_digit() {
        n -= 1;
    }
    line[..n].split(|&c| is_space(c)).next().unwrap_or_default()
}

fn analyze(lib: &Library, args: &Args) -> io::Result<()> {
    let mut analyzer = Analyzer::new(lib, args.options);
    let stdout = io::stdout().lock();
    let mut out: Box<dyn Write> = if stdout.is_terminal() {
        Box::new(stdout)
    } else {
        Box::new(BufWriter::new(stdout))
    };
    let (mut words, mut known) = (0u64, 0u64);

    let mut process = |line: &[u8]| -> io::Result<()> {
        if line.starts_with(b"#") {
            out.write_all(line.trim_ascii_end())?;
            return out.write_all(b"\n");
        }
        let word = word_of(line);
        if word.is_empty() {
            return Ok(());
        }
        let mut spelling = Word::from(word);
        let mut found = analyzer.analyze(word);
        if args.options.ignore_accents && args.lang != Lang::Latin {
            for breath in [SMOOTH, ROUGH] {
                if found.is_empty() {
                    strip_breath(&mut spelling);
                    add_breath(&mut spelling, breath);
                    found = analyzer.analyze(&spelling);
                }
            }
        }
        words += 1;
        if found.is_empty() {
            let mut line = word.to_vec();
            line.push(b'\n');
            return io::stderr().write_all(&line);
        }
        known += 1;
        out.write_all(&report::format(lib, &spelling, &mut found, args.format))
    };

    let mut read = |input: &mut dyn BufRead| -> io::Result<()> {
        let mut line = Vec::new();
        while input.read_until(b'\n', &mut line)? > 0 {
            process(&line)?;
            line.clear();
        }
        Ok(())
    };
    if args.files.is_empty() {
        read(&mut io::stdin().lock())?;
    }
    for path in &args.files {
        let file = std::fs::File::open(path)
            .map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", path.display())))?;
        read(&mut BufReader::new(file))?;
    }
    out.flush()?;
    if words > 0 {
        let share = 100.0 * known as f64 / words as f64;
        eprintln!(
            "{words} words, {known} analyzed ({share:.2}%), {} analyses, {} lemmas",
            analyzer.analyses, analyzer.lemmas
        );
    }
    Ok(())
}

fn main() -> ExitCode {
    let args = match parse_args() {
        Ok(Some(args)) => args,
        Ok(None) => {
            print!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        Err(e) => {
            eprintln!("morpheus: {e}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let run = || {
        let lib = Library::open(&args.lib, args.lang)?;
        if args.build {
            build(&lib, args.irregular)
        } else if !lib.path("steminds/nomind").exists() {
            let dir = lib.path("");
            let hint = format!("{} has not been built; run `morpheus build`", dir.display());
            Err(io::Error::new(io::ErrorKind::NotFound, hint))
        } else {
            analyze(&lib, &args)
        }
    };
    match run() {
        // Whoever reads the output has seen enough.
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("morpheus: {e}");
            ExitCode::FAILURE
        }
        Ok(()) => ExitCode::SUCCESS,
    }
}
