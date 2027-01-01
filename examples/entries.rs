//! For choosing stems: reads words, and prints each with the index entries
//! that its analyses depend on.
//!
//! usage: entries LIBRARY greek|latin < words

use morpheus::analyze::{Analyzer, Options};
use morpheus::greek::Lang;
use morpheus::library::Library;
use std::io::{BufRead, Write};

fn main() -> std::io::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let lang = if args[2] == "latin" {
        Lang::Latin
    } else {
        Lang::Greek
    };
    let lib = Library::open(args[1].as_ref(), lang)?;
    let options = Options {
        strict_case: false,
        ..Options::default()
    };
    let mut analyzer = Analyzer::new(&lib, options);
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    for word in std::io::stdin().lock().lines() {
        let word = word?;
        let found = analyzer.analyze(word.as_bytes());
        let mut entries: Vec<_> = found
            .iter()
            .map(|a| String::from_utf8_lossy(&a.entry).into_owned())
            .collect();
        // Listed compound verbs, after a @.
        for a in found.iter().filter(|a| !a.preverb.text.is_empty()) {
            let whole = [&a.preverb.text, &b"-"[..], &a.entry].concat();
            let starts = (0..whole.len()).filter(|&i| i == 0 || whole[i - 1] == b',');
            let listed = |i: &usize| {
                lib.compound_verb(&whole[*i..])
                    .is_some_and(|l| !l.is_empty())
            };
            let key = { starts }.find(listed).map(|i| &whole[i..]);
            entries.extend(
                key.map(|k| format!("@{}", String::from_utf8_lossy(k).replace(['_', '^'], ""))),
            );
        }
        entries.sort();
        entries.dedup();
        writeln!(out, "{word}\t{}", entries.join("\t"))?;
    }
    Ok(())
}
