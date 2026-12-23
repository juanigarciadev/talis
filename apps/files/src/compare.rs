//! Compares the two folders of the split view: what one has and the other lacks, and what is in both but differs.
//! It only says which: copying is done with the usual commands.

use std::{
    collections::{BTreeMap, HashSet},
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};

/// What differs, ready to be selected in each pane.
#[derive(Default, Debug)]
pub struct Difference {
    pub left: HashSet<PathBuf>,
    pub right: HashSet<PathBuf>,
    /// Items that are only on one side.
    pub missing: usize,
    /// Items on both sides with different content (a folder, if anything inside it differs).
    pub changed: usize,
}

/// Names as the system tells them apart.
fn key(name: OsString) -> OsString {
    if cfg!(windows) { name.to_string_lossy().to_lowercase().into() } else { name }
}

fn list(dir: &Path, hidden: bool) -> Option<BTreeMap<OsString, PathBuf>> {
    let entries = fs::read_dir(dir).ok()?.filter_map(Result::ok);
    let shown = entries.filter(|e| hidden || !e.metadata().is_ok_and(|m| crate::sys::is_hidden(&e.path(), crate::sys::attributes(&m))));
    Some(shown.map(|e| (key(e.file_name()), e.path())).collect())
}

/// What cannot be read counts as different: it cannot be said to be the same.
fn differ(a: &Path, b: &Path) -> bool {
    let (Ok(one), Ok(two)) = (fs::symlink_metadata(a), fs::symlink_metadata(b)) else { return true };
    if one.file_type() != two.file_type() {
        true
    } else if one.is_symlink() {
        fs::read_link(a).ok() != fs::read_link(b).ok()
    } else if one.is_dir() {
        match (list(a, true), list(b, true)) {
            (Some(x), Some(y)) => x.len() != y.len() || x.iter().any(|(name, path)| y.get(name).is_none_or(|other| differ(path, other))),
            _ => true,
        }
    } else if one.len() != two.len() {
        true
    } else if one.modified().ok() == two.modified().ok() {
        // Same size and date: taken as the same, without reading them.
        false
    } else {
        let stop = AtomicBool::new(false);
        !matches!((crate::ops::sha256(a, &stop), crate::ops::sha256(b, &stop)), (Ok(x), Ok(y)) if x == y)
    }
}

/// `None` if one of the two cannot be listed. `hidden`: whether hidden items are compared at the top.
pub fn compare(left: &Path, right: &Path, hidden: bool) -> Option<Difference> {
    let (one, two) = (list(left, hidden)?, list(right, hidden)?);
    let mut found = Difference::default();
    for (name, path) in &one {
        match two.get(name) {
            None => {
                found.missing += 1;
                found.left.insert(path.clone());
            }
            Some(other) if differ(path, other) => {
                found.changed += 1;
                found.left.insert(path.clone());
                found.right.insert(other.clone());
            }
            Some(_) => {}
        }
    }
    for (_, path) in two.iter().filter(|(name, _)| !one.contains_key(*name)) {
        found.missing += 1;
        found.right.insert(path.clone());
    }
    Some(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_what_is_missing_and_what_changed() {
        let root = std::env::temp_dir().join(format!("talis-compare-{}", std::process::id()));
        let (a, b) = (root.join("a"), root.join("b"));
        for dir in [a.join("sub"), b.join("sub")] {
            fs::create_dir_all(dir).unwrap();
        }
        for (path, text) in [("a/same", "x"), ("b/same", "x"), ("a/size", "1"), ("b/size", "22"), ("a/content", "ab"), ("b/content", "cd"), ("a/only", ""), ("a/sub/f", "1"), ("b/sub/f", "2")] {
            fs::write(root.join(path), text).unwrap();
        }
        // Different dates, so that the content is what is looked at.
        for name in ["content", "sub/f"] {
            fs::File::options().write(true).open(b.join(name)).unwrap().set_modified(std::time::UNIX_EPOCH).unwrap();
        }
        let found = compare(&a, &b, true).unwrap();
        assert_eq!((found.missing, found.changed), (1, 3));
        assert!(found.left.contains(&a.join("only")) && found.right.contains(&b.join("sub")) && !found.left.contains(&a.join("same")));
        fs::remove_dir_all(root).unwrap();
    }
}
