//! Two things about files that differ between systems: names that only change their capitals, and where to put
//! what is temporary.

use std::{
    fs,
    path::{Path, PathBuf},
};

/// Whether `to` is there only because it is `from` itself spelled with other capitals, on a disk that does not tell
/// them apart. Where it does, `a.txt` and `A.txt` are two files and renaming one over the other destroys it.
#[cfg(not(windows))]
pub fn same_entry(from: &Path, to: &Path) -> bool {
    use std::os::unix::fs::MetadataExt as _;
    let id = |p: &Path| fs::symlink_metadata(p).ok().map(|m| (m.dev(), m.ino()));
    from == to || id(from).is_some_and(|a| Some(a) == id(to))
}

/// Windows does not tell capitals apart.
#[cfg(windows)]
pub fn same_entry(from: &Path, to: &Path) -> bool {
    let lower = |p: &Path| p.to_string_lossy().to_lowercase();
    lower(from) == lower(to)
}

/// A temporary folder only this user can read. On Linux `/tmp` belongs to everyone: what is written there with the
/// usual permissions is read by anyone, and whoever creates a folder first owns it.
#[cfg(not(windows))]
pub fn private_temp() -> PathBuf {
    use std::os::unix::fs::{DirBuilderExt as _, MetadataExt as _};
    let me = fs::metadata("/proc/self").map(|m| m.uid()).ok();
    let mine = |dir: &Path| {
        // Failing because it exists is fine: what counts is what is there now.
        let _ = fs::DirBuilder::new().mode(0o700).create(dir);
        fs::symlink_metadata(dir).is_ok_and(|m| m.is_dir() && Some(m.uid()) == me && m.mode() & 0o077 == 0)
    };
    let tmp = std::env::temp_dir();
    let name = format!("talis-{}", me.unwrap_or(0));
    // Another name if someone else took the first one.
    let found = (0..100).map(|n| tmp.join(if n == 0 { name.clone() } else { format!("{name}-{n}") })).find(|dir| mine(dir));
    found.unwrap_or_else(|| {
        let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default().join(".cache");
        let _ = fs::create_dir_all(&home);
        let dir = home.join("talis-tmp");
        let _ = fs::DirBuilder::new().mode(0o700).create(&dir);
        dir
    })
}

/// Windows already gives each user a temporary folder of their own.
#[cfg(windows)]
pub fn private_temp() -> PathBuf {
    std::env::temp_dir()
}

/// Removes the `<prefix><process>` folders of `private_temp` whose process is gone: one that was killed or crashed
/// never got to delete them.
pub fn sweep(prefixes: &[&str]) {
    if !cfg!(target_os = "linux") {
        return;
    }
    for entry in fs::read_dir(private_temp()).into_iter().flatten().flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let dead = prefixes.iter().filter_map(|p| name.strip_prefix(p)).any(|pid| pid.parse::<u32>().is_ok_and(|pid| !Path::new(&format!("/proc/{pid}")).exists()));
        if dead {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

#[cfg(all(test, not(windows)))]
mod tests {
    use super::*;
    use std::os::unix::fs::MetadataExt as _;

    #[test]
    fn the_temporary_folder_is_private() {
        assert_eq!(fs::metadata(private_temp()).unwrap().mode() & 0o777, 0o700);
    }

    #[test]
    fn other_capitals_are_another_file() {
        let dir = private_temp().join(format!("case-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let (a, big) = (dir.join("a"), dir.join("A"));
        fs::write(&a, "a").unwrap();
        fs::write(&big, "A").unwrap();
        assert!(!same_entry(&a, &big) && same_entry(&a, &a));
        fs::remove_dir_all(dir).unwrap();
    }
}
