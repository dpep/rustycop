//! Replaces files on disk, so that whoever reads one sees the old file or the
//! new one, never a part.

use std::fs::{OpenOptions, Permissions};
use std::io::{self, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::sync::atomic::{AtomicI32, Ordering::SeqCst};

/// Writes `new`, unless the file is no longer `original`.
///
/// # Errors
/// In words. The file is then as it was.
pub(super) fn correct(path: &str, original: &[u8], new: &[u8]) -> Result<(), String> {
    let now = std::fs::read(path);
    if now.is_ok_and(|now| now == original) {
        return replace(path, new).map_err(|error| format!("{path}: cannot write: {error}"));
    }
    Err(format!(
        "{path} changed while rustycop was running, so it was left alone. Run it again."
    ))
}

/// The file keeps its mode, and a link stays one.
pub(super) fn replace(path: &str, new: &[u8]) -> io::Result<()> {
    let path = std::fs::canonicalize(path).unwrap_or_else(|_| path.into());
    let mode = match std::fs::metadata(&path) {
        Ok(meta) => {
            // A rename would also replace a file that nobody may write to.
            OpenOptions::new().write(true).open(&path)?;
            Some(meta.permissions().mode())
        }
        Err(_) => None,
    };
    let mut part = path.clone().into_os_string();
    part.push(format!(".{}.rustycop.tmp", std::process::id()));
    let part = Path::new(&part);
    let _hold = Hold::new();
    let result = write_new(part, new, mode).and_then(|()| std::fs::rename(part, &path));
    match result {
        Ok(()) => Ok(()),
        // The directory takes no new files. RuboCop writes the file itself then.
        Err(error) if error.kind() == io::ErrorKind::PermissionDenied && !part.exists() => {
            std::fs::write(&path, new)
        }
        Err(error) => {
            let _ = std::fs::remove_file(part);
            Err(error)
        }
    }
}

fn write_new(path: &Path, text: &[u8], mode: Option<u32>) -> io::Result<()> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    file.write_all(text)?;
    match mode {
        Some(mode) => file.set_permissions(Permissions::from_mode(mode)),
        None => Ok(()),
    }
}

/// The signals that end a program from outside, as Ctrl-C does.
const ENDING: [libc::c_int; 3] = [libc::SIGINT, libc::SIGTERM, libc::SIGHUP];

/// The one that came while they were held.
static HELD: AtomicI32 = AtomicI32::new(0);

/// Keeps those signals from ending the program until it is dropped.
struct Hold([libc::sighandler_t; 3]);

extern "C" fn note(signal: libc::c_int) {
    HELD.store(signal, SeqCst);
}

impl Hold {
    fn new() -> Self {
        let note = note as extern "C" fn(libc::c_int) as libc::sighandler_t;
        // SAFETY: the handler only stores to an atomic, which a handler may do.
        Self(ENDING.map(|signal| unsafe { libc::signal(signal, note) }))
    }
}

impl Drop for Hold {
    fn drop(&mut self) {
        for (signal, before) in ENDING.into_iter().zip(self.0) {
            // SAFETY: `before` is what `signal` returned for the same signal.
            unsafe { libc::signal(signal, before) };
        }
        let held = HELD.swap(0, SeqCst);
        if held != 0 {
            // SAFETY: a system call that takes no pointers.
            unsafe { libc::raise(held) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;
    use std::path::PathBuf;

    fn dir(name: &str) -> PathBuf {
        let dir = PathBuf::from(format!("/tmp/rustycop-write-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_corrected_file_keeps_its_mode_and_links_to_it() {
        let dir = dir("mode");
        let (file, link) = (dir.join("a.rb"), dir.join("link.rb"));
        std::fs::write(&file, "old").unwrap();
        std::fs::set_permissions(&file, Permissions::from_mode(0o751)).unwrap();
        symlink("a.rb", &link).unwrap();

        correct(link.to_str().unwrap(), b"old", b"new").unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), b"new");
        assert!(link.is_symlink());
        let mode = std::fs::metadata(&file).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o751);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_file_that_changed_or_is_read_only_is_left_alone() {
        let dir = dir("changed");
        let file = dir.join("a.rb");
        std::fs::write(&file, "edited").unwrap();
        let path = file.to_str().unwrap();
        assert!(
            correct(path, b"old", b"new")
                .unwrap_err()
                .contains("changed while")
        );

        std::fs::set_permissions(&file, Permissions::from_mode(0o444)).unwrap();
        // Root may write to it anyway.
        // SAFETY: a system call that takes no pointers.
        if unsafe { libc::getuid() } != 0 {
            assert!(correct(path, b"edited", b"new").is_err());
            assert_eq!(std::fs::read(&file).unwrap(), b"edited");
        }
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
