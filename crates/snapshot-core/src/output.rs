//! Writing the snapshot file without ever leaving a half-written one.

use std::fs::{self, File};
use std::io::{self, BufWriter, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

/// Runs `write` on a temporary file beside `path` and renames it on success: a cancelled or failed run keeps the
/// previous file, and two runs on the same path never delete each other's file.
pub fn replace_file<T>(path: &Path, write: impl FnOnce(&mut dyn Write) -> io::Result<T>) -> io::Result<T> {
    // Follow a symlink to the file it names; write straight into a pipe or device such as /dev/null.
    let path = &fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let old = fs::metadata(path).ok();
    if old.as_ref().is_some_and(|m| !m.is_file() && !m.is_dir()) {
        let mut out = BufWriter::new(File::create(path)?);
        return write(&mut out).and_then(|v| out.flush().map(|_| v));
    }
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let name = path.file_name().map_or_else(|| "snapshot".into(), |n| n.to_string_lossy().into_owned());
    let tmp = path.with_file_name(format!("{name}.{}-{}.tmp", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    let mut out = BufWriter::new(File::create(&tmp)?);
    let mut result = write(&mut out).and_then(|v| out.flush().map(|_| v));
    drop(out);
    if let Some(old) = old {
        result = result.and_then(|v| fs::set_permissions(&tmp, old.permissions()).map(|_| v));
    }
    result = result.and_then(|v| fs::rename(&tmp, path).map(|_| v));
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failure_keeps_the_previous_file() {
        let t = tempfile::tempdir().unwrap();
        let path = t.path().join("out.md");
        replace_file(&path, |w| w.write_all(b"one")).unwrap();
        let failed = replace_file(&path, |w| w.write_all(b"half").and(Err::<(), _>(io::Error::other("disk full"))));
        assert!(failed.is_err());
        assert_eq!(fs::read(&path).unwrap(), b"one");
        replace_file(&path, |w| w.write_all(b"two")).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"two");
        assert_eq!(fs::read_dir(t.path()).unwrap().count(), 1, "temporary files left behind");
    }

    #[cfg(unix)]
    #[test]
    fn symlink_and_device_targets_survive() {
        let t = tempfile::tempdir().unwrap();
        fs::write(t.path().join("real.md"), "old").unwrap();
        std::os::unix::fs::symlink("real.md", t.path().join("link.md")).unwrap();
        replace_file(&t.path().join("link.md"), |w| w.write_all(b"new")).unwrap();
        assert!(t.path().join("link.md").is_symlink());
        assert_eq!(fs::read(t.path().join("real.md")).unwrap(), b"new");
        replace_file(Path::new("/dev/null"), |w| w.write_all(b"x")).unwrap();
        assert!(!fs::metadata("/dev/null").unwrap().is_file());
    }
}
