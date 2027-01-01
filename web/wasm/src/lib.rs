//! The functions that `morpheus.js` calls. Data is passed in buffers made by
//! `alloc`; a result is a pointer to a 4-byte length and that many bytes.

use morpheus::analyze::{Analyzer, Options};
use morpheus::form::{GkWord, Info};
use morpheus::greek::Lang;
use morpheus::library::Library;
use morpheus::pack::{decode_base, Stems};
use morpheus::report::preferred;
use morpheus::squeeze::Unsqueezer;

pub struct Handle {
    lib: Library,
    stems: Stems,
    result: Vec<u8>,
}

#[no_mangle]
pub extern "C" fn alloc(size: usize) -> *mut u8 {
    Box::into_raw(vec![0u8; size].into_boxed_slice()) as *mut u8
}

/// Take back a buffer made by [`alloc`].
///
/// # Safety
/// `data` has to come from `alloc(size)`, and not be used again.
unsafe fn take(data: *mut u8, size: usize) -> Box<[u8]> {
    Box::from_raw(std::ptr::slice_from_raw_parts_mut(data, size))
}

/// Start to decode a file; null if it is damaged.
///
/// # Safety
/// See [`take`].
#[no_mangle]
pub unsafe extern "C" fn unpack(data: *mut u8, size: usize) -> *mut Unsqueezer {
    match Unsqueezer::new(take(data, size).into_vec()) {
        Ok(work) => Box::into_raw(Box::new(work)),
        Err(_) => std::ptr::null_mut(),
    }
}

/// Decode up to `limit` more bytes; true at the end.
///
/// # Safety
/// `work` has to come from [`unpack`].
#[no_mangle]
pub unsafe extern "C" fn step(work: *mut Unsqueezer, limit: usize) -> bool {
    (*work).step(limit)
}

/// Make an analyzer from the endings and rules; null if they are damaged.
///
/// # Safety
/// `work` has to come from [`unpack`], and not be used again.
#[no_mangle]
pub unsafe extern "C" fn open(latin: bool, work: *mut Unsqueezer) -> *mut Handle {
    let lang = if latin { Lang::Latin } else { Lang::Greek };
    match decode_base(lang, Box::from_raw(work).streams) {
        Ok(lib) => Box::into_raw(Box::new(Handle {
            lib,
            stems: Stems::default(),
            result: Vec::new(),
        })),
        Err(_) => std::ptr::null_mut(),
    }
}

/// Add a pack of stems.
///
/// # Safety
/// `handle` has to come from [`open`]; `work` is as for that.
#[no_mangle]
pub unsafe extern "C" fn add(handle: *mut Handle, work: *mut Unsqueezer) -> bool {
    let h = &mut *handle;
    let added = h.stems.add(Box::from_raw(work).streams).is_ok();
    h.stems.install(&mut h.lib);
    added
}

/// # Safety
/// `handle` has to come from [`open`], and not be used again.
#[no_mangle]
pub unsafe extern "C" fn close(handle: *mut Handle) {
    drop(Box::from_raw(handle));
}

/// Analyze a word. Options: 1 to ignore accents, 2 to keep capitals.
///
/// # Safety
/// `handle` has to come from [`open`]; for the word, see [`take`].
#[no_mangle]
pub unsafe extern "C" fn analyze(
    handle: *mut Handle,
    word: *mut u8,
    size: usize,
    options: u32,
) -> *const u8 {
    let h = &mut *handle;
    let options = Options {
        strict_case: options & 2 != 0,
        ignore_accents: options & 1 != 0,
        ..Options::default()
    };
    let found = Analyzer::new(&h.lib, options).analyze(&take(word, size));
    let mut out = vec![0; 4];
    for a in preferred(&found) {
        write(&h.lib, a, &mut out);
    }
    let length = (out.len() - 4) as u32;
    out[..4].copy_from_slice(&length.to_le_bytes());
    h.result = out;
    h.result.as_ptr()
}

/// One line of tab-separated fields.
fn write(lib: &Library, a: &GkWord, out: &mut Vec<u8>) {
    let info: &Info = &a.info;
    let form = info.form.to_bits().to_string();
    let columns = lib.keys.describe_columns(info, b" ", true);
    let mut columns = columns.split(|&c| c == b'\t').skip(1);
    let mut column = || columns.next().unwrap_or_default();
    let class: &[u8] = if a.is_participle() || a.is_verbal() {
        b"v"
    } else if a.is_adjectival() {
        b"a"
    } else {
        b"n"
    };
    let fields: [&[u8]; 11] = [
        &a.lemma,
        &a.work_word,
        &a.preverb.text,
        &a.augment.text,
        &a.stem.text,
        &a.ending.text,
        form.as_bytes(),
        class,
        column(),
        column(),
        column(),
    ];
    out.extend(fields.join(&b'\t'));
    out.push(b'\n');
}
