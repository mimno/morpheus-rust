//! A port of the macOS libc `qsort`.
//!
//! Morpheus sorts endings, stems and analyses with comparison functions that
//! treat many distinct items as equal, and `qsort` is not stable. The order of
//! such ties reaches the indices and the printed analyses, so getting the same
//! bytes as the C program requires the same algorithm: Bentley and McIlroy's
//! quicksort with Apple's heapsort fallback.

pub fn qsort<T>(a: &mut [T], cmp: &mut impl FnMut(&T, &T) -> i32) {
    if a.len() > 1 {
        let depth = 2 * (usize::BITS - 1 - a.len().leading_zeros()) as i32;
        sort(a, cmp, depth);
    }
}

fn med3<T>(v: &[T], a: usize, b: usize, c: usize, cmp: &mut impl FnMut(&T, &T) -> i32) -> usize {
    if cmp(&v[a], &v[b]) < 0 {
        if cmp(&v[b], &v[c]) < 0 {
            b
        } else if cmp(&v[a], &v[c]) < 0 {
            c
        } else {
            a
        }
    } else if cmp(&v[b], &v[c]) > 0 {
        b
    } else if cmp(&v[a], &v[c]) < 0 {
        a
    } else {
        c
    }
}

fn sort<T>(mut v: &mut [T], cmp: &mut impl FnMut(&T, &T) -> i32, mut depth: i32) {
    loop {
        let n = v.len();
        if depth <= 0 {
            heapsort(v, cmp);
            return;
        }
        depth -= 1;
        if n <= 7 {
            insertion(v, cmp, usize::MAX);
            return;
        }
        let (mut pl, mut pm, mut pn) = (0, n / 2, n - 1);
        if n > 40 {
            let d = n / 8;
            pl = med3(v, pl, pl + d, pl + 2 * d, cmp);
            pm = med3(v, pm - d, pm, pm + d, cmp);
            pn = med3(v, pn - 2 * d, pn - d, pn, cmp);
        }
        pm = med3(v, pl, pm, pn, cmp);
        v.swap(0, pm);

        // Three-way partition; items equal to the pivot collect at both ends.
        // `pc` and `pd` are one past the element the C pointers refer to.
        let (mut pa, mut pb, mut pc, mut pd) = (1, 1, n, n);
        let mut swapped = false;
        loop {
            while pb < pc {
                let r = cmp(&v[pb], &v[0]);
                if r > 0 {
                    break;
                }
                if r == 0 {
                    swapped = true;
                    v.swap(pa, pb);
                    pa += 1;
                }
                pb += 1;
            }
            while pb < pc {
                let r = cmp(&v[pc - 1], &v[0]);
                if r < 0 {
                    break;
                }
                if r == 0 {
                    swapped = true;
                    v.swap(pc - 1, pd - 1);
                    pd -= 1;
                }
                pc -= 1;
            }
            if pb >= pc {
                break;
            }
            v.swap(pb, pc - 1);
            swapped = true;
            pb += 1;
            pc -= 1;
        }
        let r = pa.min(pb - pa);
        for i in 0..r {
            v.swap(i, pb - r + i);
        }
        let r = (pd - pc).min(n - pd);
        for i in 0..r {
            v.swap(pb + i, n - r + i);
        }
        // No swaps means the input was probably nearly sorted already.
        if !swapped && insertion(v, cmp, 1 + n / 4) {
            return;
        }
        let low = pb - pa;
        let high = pd - pc;
        if low > 1 {
            sort(&mut v[..low], cmp, depth);
        }
        if high <= 1 {
            return;
        }
        v = &mut v[n - high..];
    }
}

/// Insertion sort that gives up (returning false) after `limit` swaps.
fn insertion<T>(v: &mut [T], cmp: &mut impl FnMut(&T, &T) -> i32, limit: usize) -> bool {
    let mut swaps = 0;
    for m in 1..v.len() {
        let mut l = m;
        while l > 0 && cmp(&v[l - 1], &v[l]) > 0 {
            v.swap(l, l - 1);
            swaps += 1;
            if swaps > limit {
                return false;
            }
            l -= 1;
        }
    }
    true
}

/// The BSD heapsort: sift the hole to a leaf, then bubble the key back up.
fn heapsort<T>(v: &mut [T], cmp: &mut impl FnMut(&T, &T) -> i32) {
    let n = v.len();
    if n <= 1 {
        return;
    }
    // 1-based heap positions, as in the original.
    for l in (1..=n / 2).rev() {
        let mut i = l;
        while 2 * i <= n {
            let mut j = 2 * i;
            if j < n && cmp(&v[j - 1], &v[j]) < 0 {
                j += 1;
            }
            if cmp(&v[j - 1], &v[i - 1]) <= 0 {
                break;
            }
            v.swap(i - 1, j - 1);
            i = j;
        }
    }
    for end in (1..n).rev() {
        // The last element is the key; the root goes to its slot. Swapping
        // the key along the sifted path is the same as moving a hole.
        v.swap(0, end);
        let m = end;
        let mut i = 1;
        while 2 * i <= m {
            let mut j = 2 * i;
            if j < m && cmp(&v[j - 1], &v[j]) < 0 {
                j += 1;
            }
            v.swap(i - 1, j - 1);
            i = j;
        }
        while i > 1 {
            let parent = i / 2;
            if cmp(&v[i - 1], &v[parent - 1]) < 0 {
                break;
            }
            v.swap(i - 1, parent - 1);
            i = parent;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::c_void;

    extern "C" {
        #[link_name = "qsort"]
        fn libc_qsort(
            base: *mut c_void,
            n: usize,
            size: usize,
            cmp: extern "C" fn(*const c_void, *const c_void) -> i32,
        );
    }

    extern "C" fn by_key(a: *const c_void, b: *const c_void) -> i32 {
        let (a, b) = unsafe { (*(a as *const (u32, u32)), *(b as *const (u32, u32))) };
        a.0 as i32 - b.0 as i32
    }

    #[test]
    fn sorts() {
        let mut v = [3, 1, 2, 9, 7, 7, 0, 5, 4, 4, 8];
        qsort(&mut v, &mut |a, b| a - b);
        assert_eq!(v, [0, 1, 2, 3, 4, 4, 5, 7, 7, 8, 9]);
    }

    /// Ties must land where the system `qsort` puts them.
    #[test]
    #[cfg(target_os = "macos")]
    fn ties_match_libc() {
        let mut seed = 12345u64;
        let mut rand = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 20) as u32
        };
        for round in 0..6000 {
            let n = rand() as usize % if round % 50 == 0 { 5000 } else { 120 };
            let range = 1 + rand() % (1 + n as u32 * 2);
            let shape = rand() % 5;
            let mut ours: Vec<(u32, u32)> = (0..n as u32)
                .map(|i| {
                    let key = match shape {
                        0 => i * range / (n as u32 + 1),
                        1 => (n as u32 - i) * range / (n as u32 + 1),
                        2 => (i ^ (i >> 1)) % range,
                        3 if i % 17 != 0 => i,
                        _ => rand() % range,
                    };
                    (key, i)
                })
                .collect();
            let mut theirs = ours.clone();
            qsort(&mut ours, &mut |a, b| a.0 as i32 - b.0 as i32);
            unsafe { libc_qsort(theirs.as_mut_ptr().cast(), n, 8, by_key) };
            assert_eq!(ours, theirs, "round {round}, n {n}, shape {shape}");
        }
    }

    /// An adversarial comparator (McIlroy's "killer" input) forces the
    /// heapsort fallback.
    #[test]
    #[cfg(target_os = "macos")]
    fn heapsort_fallback_matches_libc() {
        for n in [200usize, 1000, 3000] {
            let mut val = vec![u32::MAX; n];
            let (mut solid, mut candidate) = (0, 0usize);
            let mut idx: Vec<usize> = (0..n).collect();
            qsort(&mut idx, &mut |&x, &y| {
                if val[x] == u32::MAX && val[y] == u32::MAX {
                    let pick = if x == candidate { x } else { y };
                    val[pick] = solid;
                    solid += 1;
                }
                if val[x] == u32::MAX {
                    candidate = x;
                } else if val[y] == u32::MAX {
                    candidate = y;
                }
                (val[x] as i64 - val[y] as i64).signum() as i32
            });
            let mut ours: Vec<(u32, u32)> = val
                .iter()
                .enumerate()
                .map(|(i, &v)| (v.min(n as u32) / 2, i as u32))
                .collect();
            let mut theirs = ours.clone();
            qsort(&mut ours, &mut |a, b| a.0 as i32 - b.0 as i32);
            unsafe { libc_qsort(theirs.as_mut_ptr().cast(), n, 8, by_key) };
            assert_eq!(ours, theirs, "n {n}");
        }
    }
}
