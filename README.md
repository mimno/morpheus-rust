# Morpheus in Rust

A port of the Morpheus morphological analyzer for Ancient Greek (in beta code)
and Latin, from the [Perseus Digital Library](https://github.com/PerseusDL/morpheus).
It needs none of the C code, `make`, or Perl. `stemlib` holds the source files of
the original's stem library, unchanged.

```
cargo build --release

target/release/morpheus build          # Greek: compile endings, index stems
target/release/morpheus build -L       # Latin
target/release/morpheus < words        # analyze words, one per line
target/release/morpheus -L < words
```

The stem library is looked for in `./stemlib`; to run from elsewhere, set
`MORPHLIB` or use `--lib`.

`morpheus build` writes its files next to the sources in the stem library, where
the C programs put them. They have the same format, so either version can use a
library that the other has built. Run it again after changing a source file.
`morpheus --help` lists the options.

## In the browser

[`web`](web) has a JavaScript library for Greek and Latin that needs no server, with
stems chosen to cover most running words in a small download.

## Differences from the C version

The analyses are the same. What changes is around them:

- One program replaces `buildend`, `indendtables`, `buildderiv`,
  `indderivtables`, `buildword`, `indexnoms`, `do_conj`, `indexvbs` and
  `cruncher`, along with the makefile rules and Perl scripts that connect them.
- Output formats have names: `-f lexicon` is `cruncher -Px`, `database` is `-d`,
  `pieces` is `-Pp`, `endings` is `-Pe` and `lemmas` is `-l`. The default is
  the format of `cruncher` without options. The display format that used the
  SMarTa font encoding is gone.
- Named files are read as they are and results go to standard output. There are
  no `.words`, `.morph`, `.failed` and `.stats` files. Words that could not be
  analyzed still go to standard error.
- In the `endings` format, a word without inflection has an empty field where
  the C program repeats the field of an earlier word.
- `steminds/entitylist.txt`, which no program reads, is not written.
- The files of expanded irregular words (`nom.irreg`, `vbs.irreg`) are used as
  they are in the repository. `morpheus build --irregular` expands them again,
  with the same result as the current C code. Note that this loses some
  accents that the files in the repository have, such as `*zhno/s`.

Some behavior that looks odd is kept because the results depend on it; comments
in the source point it out.

## Tests

`cargo test --release` runs unit tests, builds both libraries in a temporary
directory, and compares analyses with the output of the C program in
`tests/data`.

## Source

- `text`, `greek`, `form`, `keys`: words, letters and accents, and grammatical
  descriptions and their names
- `endings`, `contract`, `euphony`, `endfile`: compiling the tables of endings
- `conjugate`, `stems`, `index`: conjugating verbs and indexing stems
- `library`, `matching`, `derive`: looking up endings, stems and derived stems
- `generate`, `augment`, `accent`, `preverb`: building words from their pieces
- `analyze`, `crasis`, `report`: finding and printing analyses

## Copyright and license

Morpheus and its stem library come from the Perseus Digital Library. Tufts
University holds the overall copyright to the Perseus Digital Library. The
original repository is licensed under a [Creative Commons Attribution-ShareAlike
3.0 United States License](https://creativecommons.org/licenses/by-sa/3.0/us/),
and asks that modifications be offered to Perseus. This port is a derivative work
under the same license.
