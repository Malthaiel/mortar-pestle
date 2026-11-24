//! Names in the order people count them: runs of digits as numbers ("file2" before
//! "file10"), GNOME Files' order (and Obsidian's, a numeric `localeCompare`). The File
//! Explorer's, moved here when Notes' side list became its second user (M&P Notes plan
//! step 1). Callers compare the names lower-cased. And `score`, the letter matcher
//! the Start menu finds programs with, moved here when Notes' picture picker became its
//! second user (Notes Icons plan step 2).

use std::cmp::Ordering;

/// Runs of digits compare as numbers ("file2" < "file10"), the rest letter by letter.
pub fn natural(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a.as_bytes(), b.as_bytes());
    loop {
        match (a.first(), b.first()) {
            (None, None) => return Ordering::Equal,
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let run = |s: &[u8]| s.iter().take_while(|c| c.is_ascii_digit()).count();
                let (na, nb) = (run(a), run(b));
                let (da, db) = (&a[..na], &b[..nb]);
                let trim = |d: &[u8]| d.iter().position(|&c| c != b'0').map_or(&d[d.len()..], |i| &d[i..]).to_vec();
                let (ta, tb) = (trim(da), trim(db));
                let by = ta.len().cmp(&tb.len()).then_with(|| ta.cmp(&tb)).then_with(|| na.cmp(&nb));
                if by != Ordering::Equal {
                    return by;
                }
                (a, b) = (&a[na..], &b[nb..]);
            }
            (Some(x), Some(y)) => {
                if x != y {
                    return x.cmp(y);
                }
                (a, b) = (&a[1..], &b[1..]);
            }
        }
    }
}

/// Windows' `match` (`Launcher.jsx`), 1-1: the letters of `q` (lower case) in
/// order anywhere in `name`, case-blind; each scores 1, 2 more right after the
/// last, 3 more at a word's start (fzf's bonuses). -1 = no match.
pub fn score(q: &str, name: &str) -> i32 {
    let s: Vec<char> = name.to_lowercase().chars().collect();
    let q: Vec<char> = q.chars().collect();
    let (mut i, mut score, mut prev) = (0, 0, usize::MAX);
    for (j, &c) in s.iter().enumerate() {
        if i == q.len() {
            break;
        }
        if c != q[i] {
            continue;
        }
        let run = j > 0 && prev == j - 1;
        let start = j == 0 || !matches!(s[j - 1], 'a'..='z' | '0'..='9');
        score += 1 + if run { 2 } else { 0 } + if start { 3 } else { 0 };
        prev = j;
        i += 1;
    }
    if i == q.len() { score } else { -1 }
}

#[cfg(test)]
mod tests {
    use super::{natural, score};

    #[test]
    fn windows_match() {
        // f at a word start (1 + 3), the second f after a gap (1).
        assert_eq!(score("ff", "Firefox"), 5);
        // Greedy leftmost, as Windows: the first f (1 + 3), then o (1), then x right after (1 + 2).
        assert_eq!(score("fox", "Firefox"), 8);
        assert_eq!(score("xf", "Firefox"), -1);
        assert!(score("obs", "OBS Studio") > score("obs", "Volume Control Bits"));
        assert_eq!(score("", "Anything"), 0);
        // After a dash is a word's start (a picture's name).
        assert!(score("au", "arrow-up") > score("au", "aqua"));
    }

    #[test]
    fn people_count() {
        let mut v = vec!["file10", "file2", "File1", "a", "file02"];
        v.sort_by(|a, b| natural(&a.to_lowercase(), &b.to_lowercase()));
        assert_eq!(v, ["a", "File1", "file2", "file02", "file10"]);
    }
}
