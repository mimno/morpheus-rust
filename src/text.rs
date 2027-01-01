//! Short inline byte strings.
//!
//! Morpheus works on beta code, which is ASCII, and edits words in place
//! constantly. [`Word`] is a small `Copy` buffer, so the structures that hold a
//! dozen of them can be duplicated without allocating.

use std::ops::{Deref, DerefMut};

const CAP: usize = 95;

/// Longest word the analyzer accepts is one less than this.
pub const MAX_WORD: usize = 60;
/// Limit on the strings that hold lists of keys.
pub const LONG: usize = 1024;

/// A byte string of at most `CAP` bytes. Anything longer is truncated.
#[derive(Clone, Copy)]
pub struct Word {
    len: u8,
    buf: [u8; CAP],
}

impl Default for Word {
    fn default() -> Self {
        Word::new()
    }
}

impl Deref for Word {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        &self.buf[..self.len as usize]
    }
}

impl DerefMut for Word {
    fn deref_mut(&mut self) -> &mut [u8] {
        &mut self.buf[..self.len as usize]
    }
}

impl From<&[u8]> for Word {
    fn from(s: &[u8]) -> Self {
        let mut w = Word::new();
        w.cat(s);
        w
    }
}

impl<const N: usize> From<&[u8; N]> for Word {
    fn from(s: &[u8; N]) -> Self {
        Word::from(&s[..])
    }
}

impl PartialEq for Word {
    fn eq(&self, other: &Word) -> bool {
        self[..] == other[..]
    }
}

impl std::fmt::Debug for Word {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}", String::from_utf8_lossy(self))
    }
}

impl Word {
    pub const fn new() -> Self {
        Word {
            len: 0,
            buf: [0; CAP],
        }
    }

    pub fn clear(&mut self) {
        self.len = 0;
    }

    pub fn push(&mut self, c: u8) {
        if (self.len as usize) < CAP {
            self.buf[self.len as usize] = c;
            self.len += 1;
        }
    }

    pub fn cat(&mut self, s: &[u8]) {
        let at = self.len as usize;
        let n = s.len().min(CAP - at);
        self.buf[at..at + n].copy_from_slice(&s[..n]);
        self.len += n as u8;
    }

    /// Append, keeping the result shorter than `MAX_WORD`.
    pub fn cat_word(&mut self, s: &[u8]) {
        self.cat(s);
        if self.len() >= MAX_WORD {
            self.truncate(MAX_WORD - 1);
        }
    }

    pub fn truncate(&mut self, n: usize) {
        self.len = self.len.min(n as u8);
    }

    pub fn pop(&mut self) {
        self.len = self.len.saturating_sub(1);
    }

    pub fn insert(&mut self, i: usize, c: u8) {
        let n = self.len as usize;
        if n < CAP && i <= n {
            self.buf.copy_within(i..n, i + 1);
            self.buf[i] = c;
            self.len += 1;
        }
    }

    pub fn remove(&mut self, i: usize) {
        let n = self.len as usize;
        if i < n {
            self.buf.copy_within(i + 1..n, i);
            self.len -= 1;
        }
    }

    pub fn retain(&mut self, keep: impl Fn(u8) -> bool) {
        let mut out = 0;
        for i in 0..self.len as usize {
            let c = self.buf[i];
            if keep(c) {
                self.buf[out] = c;
                out += 1;
            }
        }
        self.len = out as u8;
    }

    /// Overwrite the `n`th byte from the end (1 is the last byte).
    pub fn set_last(&mut self, n: usize, c: u8) {
        let len = self.len as usize;
        if n >= 1 && n <= len {
            self.buf[len - n] = c;
        }
    }

    /// Replace the text from `from` to the end.
    pub fn set_tail(&mut self, from: usize, s: &[u8]) {
        self.truncate(from);
        self.cat(s);
    }

    /// Run `f` on the part of the word that starts at `from`, as if that part
    /// were a word of its own.
    pub fn edit_tail(&mut self, from: usize, f: impl FnOnce(&mut Word)) {
        let mut tail = Word::from(&self[from.min(self.len())..]);
        f(&mut tail);
        self.set_tail(from, &tail);
    }
}

/// Bounds-tolerant reads: anything outside the string is 0, like the
/// terminator of a C string.
pub trait Peek {
    fn at(&self, i: usize) -> u8;
    /// The `n`th byte from the end (1 is the last byte).
    fn from_end(&self, n: usize) -> u8;
}

impl Peek for [u8] {
    fn at(&self, i: usize) -> u8 {
        self.get(i).copied().unwrap_or(0)
    }
    fn from_end(&self, n: usize) -> u8 {
        if n >= 1 && n <= self.len() {
            self[self.len() - n]
        } else {
            0
        }
    }
}

/// C `isspace`, which unlike `is_ascii_whitespace` includes vertical tab.
pub fn is_space(c: u8) -> bool {
    matches!(c, b' ' | b'\t'..=b'\r')
}

pub fn is_blank(s: &[u8]) -> bool {
    s.iter().all(|&c| is_space(c))
}

/// C `strchr(set, c) != NULL`: the end of a word (0) is always found.
pub fn in_set(set: &[u8], c: u8) -> bool {
    c == 0 || set.contains(&c)
}

pub fn find(needle: &[u8], hay: &[u8]) -> Option<usize> {
    if needle.is_empty() || needle.len() > hay.len() {
        return None;
    }
    let first = needle[0];
    (0..=hay.len() - needle.len()).find(|&i| hay[i] == first && hay[i..].starts_with(needle))
}

/// Append to a key list, keeping the total under [`LONG`].
pub fn cat_long(dst: &mut Vec<u8>, s: &[u8]) {
    dst.extend_from_slice(s);
    dst.truncate(LONG - 1);
}

pub fn comma_to_space(s: &mut [u8]) {
    for c in s {
        if *c == b',' {
            *c = b' ';
        }
    }
}

pub fn colon_to_space(s: &mut [u8]) {
    for c in s {
        if *c == b':' {
            *c = b' ';
        }
    }
}

/// Split the first whitespace-delimited token off `s`, returning the token and
/// the rest with leading space removed.
pub fn split_key(s: &[u8]) -> Option<(&[u8], &[u8])> {
    let start = s.iter().position(|&c| !is_space(c))?;
    let s = &s[start..];
    let end = s.iter().position(|&c| is_space(c)).unwrap_or(s.len());
    Some((&s[..end], skip_space(&s[end..])))
}

pub fn skip_space(s: &[u8]) -> &[u8] {
    let n = s.iter().position(|&c| !is_space(c)).unwrap_or(s.len());
    &s[n..]
}

/// Iterate over the whitespace-delimited tokens of `s`.
pub fn keys(s: &[u8]) -> impl Iterator<Item = &[u8]> {
    s.split(|&c| is_space(c)).filter(|t| !t.is_empty())
}

/// Iterate over lines, each including its newline, split where a C `fgets` with
/// a buffer of `size` would split them. Yields the offset of each piece too.
pub fn lines(data: &[u8], size: usize) -> impl Iterator<Item = (usize, &[u8])> {
    let mut pos = 0;
    std::iter::from_fn(move || {
        if pos >= data.len() {
            return None;
        }
        let window = &data[pos..data.len().min(pos + size - 1)];
        let n = window
            .iter()
            .position(|&c| c == b'\n')
            .map_or(window.len(), |i| i + 1);
        let start = pos;
        pos += n;
        Some((start, &data[start..pos]))
    })
}

/// Lines of a rule file, without blank lines and `#` comments.
pub fn table_lines(data: &[u8]) -> impl Iterator<Item = &[u8]> {
    lines(data, 1024)
        .map(|(_, l)| l)
        .filter(|l| !is_blank(l) && l[0] != b'#')
}
