use std::cmp::Ordering;
use std::os::unix::ffi::OsStrExt;

use super::list::Entry;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SortKey {
    Name,
    NameIgnoreCase,
    Extension,
    Size,
    Modified,
    /// As they were found. Only lists have such an order.
    Original,
}

impl SortKey {
    const ALL: [Self; 6] = [
        Self::Name,
        Self::NameIgnoreCase,
        Self::Extension,
        Self::Size,
        Self::Modified,
        Self::Original,
    ];

    /// Those that make sense in a directory, or in a list.
    pub fn offered(in_list: bool) -> &'static [Self] {
        if in_list { &Self::ALL } else { &Self::ALL[..5] }
    }

    /// Name in the state file.
    pub fn id(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::NameIgnoreCase => "iname",
            Self::Extension => "ext",
            Self::Size => "size",
            Self::Modified => "mtime",
            Self::Original => "original",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.id() == id)
    }

    /// The message with its name.
    pub fn label(self) -> &'static str {
        match self {
            Self::Name => "sort-name",
            Self::NameIgnoreCase => "sort-iname",
            Self::Extension => "sort-ext",
            Self::Size => "sort-size",
            Self::Modified => "sort-mtime",
            Self::Original => "sort-original",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Sort {
    pub key: SortKey,
    pub reverse: bool,
}

impl Default for Sort {
    fn default() -> Self {
        Self {
            key: SortKey::Name,
            reverse: false,
        }
    }
}

impl Sort {
    pub const ORIGINAL: Self = Self {
        key: SortKey::Original,
        reverse: false,
    };

    /// Directories first, then the key, then the name.
    pub fn compare(self, a: &Entry, b: &Entry) -> Ordering {
        let by_dir = b.is_dir().cmp(&a.is_dir());
        if by_dir != Ordering::Equal {
            return by_dir;
        }
        let (x, y) = (a.name.as_bytes(), b.name.as_bytes());
        let by_key = match self.key {
            SortKey::Name | SortKey::Original => Ordering::Equal,
            SortKey::NameIgnoreCase => compare(x, y, true),
            SortKey::Extension => natural_cmp(extension(x), extension(y)),
            SortKey::Size => a.size.cmp(&b.size),
            SortKey::Modified => a.mtime.cmp(&b.mtime),
        };
        let order = by_key.then_with(|| natural_cmp(x, y));
        if self.reverse { order.reverse() } else { order }
    }

    pub fn apply(self, entries: &mut [Entry]) {
        match self.key {
            SortKey::Original if self.reverse => entries.reverse(),
            SortKey::Original => {}
            // Stable: in a list two files may have the same name.
            _ => entries.sort_by(|a, b| self.compare(a, b)),
        }
    }
}

fn extension(name: &[u8]) -> &[u8] {
    match name.iter().rposition(|&b| b == b'.') {
        Some(i) if i > 0 => &name[i + 1..],
        _ => b"",
    }
}

/// `v2` before `v10`. A total order: names that only differ in leading zeros
/// fall back to their bytes.
pub fn natural_cmp(a: &[u8], b: &[u8]) -> Ordering {
    compare(a, b, false).then_with(|| a.cmp(b))
}

fn digits(s: &[u8]) -> usize {
    s.iter().take_while(|b| b.is_ascii_digit()).count()
}

fn compare(a: &[u8], b: &[u8], ignore_case: bool) -> Ordering {
    let fold = |b: u8| {
        if ignore_case {
            b.to_ascii_lowercase()
        } else {
            b
        }
    };
    let (mut i, mut j) = (0, 0);
    loop {
        match (a.get(i), b.get(j)) {
            (None, None) => return Ordering::Equal,
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let (na, nb) = (digits(&a[i..]), digits(&b[j..]));
                let strip = |s: &[u8]| s.iter().take_while(|&&c| c == b'0').count();
                let (ra, rb) = (&a[i..i + na], &b[j..j + nb]);
                let (ra, rb) = (&ra[strip(ra)..], &rb[strip(rb)..]);
                let order = ra.len().cmp(&rb.len()).then_with(|| ra.cmp(rb));
                if order != Ordering::Equal {
                    return order;
                }
                i += na;
                j += nb;
            }
            (Some(&x), Some(&y)) => {
                let order = fold(x).cmp(&fold(y));
                if order != Ordering::Equal {
                    return order;
                }
                i += 1;
                j += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn numbers_sort_by_value() {
        let mut names = vec!["v10", "v2", "a", "v02", "v1b", "v1", "V3"];
        names.sort_by(|a, b| natural_cmp(a.as_bytes(), b.as_bytes()));
        assert_eq!(names, ["V3", "a", "v1", "v1b", "v02", "v2", "v10"]);
    }

    proptest! {
        #[test]
        fn natural_order_is_total(a in "[a0-2]{0,6}", b in "[a0-2]{0,6}", c in "[a0-2]{0,6}") {
            let (a, b, c) = (a.as_bytes(), b.as_bytes(), c.as_bytes());
            prop_assert_eq!(natural_cmp(a, b), natural_cmp(b, a).reverse());
            prop_assert_eq!(natural_cmp(a, b) == Ordering::Equal, a == b);
            if natural_cmp(a, b).is_le() && natural_cmp(b, c).is_le() {
                prop_assert!(natural_cmp(a, c).is_le());
            }
        }
    }
}
