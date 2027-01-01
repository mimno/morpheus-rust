//! Builds the Greek and Latin libraries from their sources, and compares the
//! analyses of some words, and of misspelled ones, with the output of the
//! original C program.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

fn check(language: &str, flag: &str, name: &str) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let lib = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&lib);
    for part in [
        "rule_files",
        "endtables/source",
        "endtables/basics",
        "derivs/source",
        "stemsrc",
    ] {
        let source = root.join("stemlib").join(language).join(part);
        copy_dir(&source, &lib.join(language).join(part));
    }
    let morpheus = || {
        let mut command = Command::new(env!("CARGO_BIN_EXE_morpheus"));
        command.env("MORPHLIB", &lib);
        command
    };
    let run = morpheus().args(["build", flag]).output().unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );

    let data = |ending: &str| root.join(format!("tests/data/{name}.{ending}"));
    let run = morpheus().arg(flag).arg(data("words")).output().unwrap();
    assert!(run.status.success());
    let expected = fs::read_to_string(data("expected")).unwrap();
    let got = String::from_utf8(run.stdout).unwrap();
    for (e, g) in expected.lines().zip(got.lines()) {
        assert_eq!(e, g);
    }
    assert_eq!(expected.len(), got.len());
}

#[test]
fn greek() {
    check("Greek", "-G", "greek");
}

#[test]
fn latin() {
    check("Latin", "-L", "latin");
}
