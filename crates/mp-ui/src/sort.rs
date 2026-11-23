//! Names in the order people count them: runs of digits as numbers ("file2" before
//! "file10"), GNOME Files' order (and Obsidian's, a numeric `localeCompare`). The File
//! Explorer's, moved here when Notes' side list became its second user (M&P Notes plan
//! step 1). Callers compare the names lower-cased.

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

#[cfg(test)]
mod tests {
    use super::natural;

    #[test]
    fn people_count() {
        let mut v = vec!["file10", "file2", "File1", "a", "file02"];
        v.sort_by(|a, b| natural(&a.to_lowercase(), &b.to_lowercase()));
        assert_eq!(v, ["a", "File1", "file2", "file02", "file10"]);
    }
}
