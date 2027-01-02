//! Replaces files on disk, so that whoever reads one sees the old file or the
//! new one, never a part.

use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{MetadataExt, fchown};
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
        "{path} changed while RustyCop was running, so it was left alone. Run it again."
    ))
}

/// The file keeps its owner, mode and attributes, and links to it stay.
pub(super) fn replace(path: &str, new: &[u8]) -> io::Result<()> {
    let path = std::fs::canonicalize(path).unwrap_or_else(|_| path.into());
    // A rename would also replace a file that nobody may write to.
    let old = match OpenOptions::new().read(true).write(true).open(&path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        old => Some(old?),
    };
    let mut part = path.clone().into_os_string();
    part.push(format!(".{}.rustycop.tmp", std::process::id()));
    let part = Path::new(&part);
    let _hold = Hold::new();
    let result = write_new(part, new, old.as_ref()).and_then(|can_replace| {
        can_replace
            .then(|| std::fs::rename(part, &path))
            .transpose()
    });
    if matches!(result, Ok(Some(()))) {
        return Ok(());
    }
    let has_part = match &result {
        Err(error) => error.kind() != io::ErrorKind::PermissionDenied || part.exists(),
        Ok(_) => true,
    };
    if has_part {
        let _ = std::fs::remove_file(part);
    }
    match (result, old) {
        // Another file can't take its place, or the directory takes no new ones.
        (Ok(_), Some(old)) => overwrite(old, new),
        (Err(_), Some(old)) if !has_part => overwrite(old, new),
        (Err(error), _) => Err(error),
        (Ok(_), None) => unreachable!("nothing to keep"),
    }
}

/// Whether the new file is like the old one in all but its text.
fn write_new(path: &Path, text: &[u8], old: Option<&File>) -> io::Result<bool> {
    let before = old.map(File::metadata).transpose()?;
    if before.as_ref().is_some_and(|before| before.nlink() > 1) {
        return Ok(false);
    }
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    file.write_all(text)?;
    let (Some(old), Some(before)) = (old, before) else {
        return Ok(true);
    };
    let now = file.metadata()?;
    if now.uid() != before.uid()
        || now.gid() != before.gid() && fchown(&file, None, Some(before.gid())).is_err()
        || !copy_attributes(old, &file)
    {
        return Ok(false);
    }
    // Last, as a new owner can change it.
    file.set_permissions(before.permissions())?;
    Ok(true)
}

/// Extended attributes and access lists.
#[cfg(target_vendor = "apple")]
fn copy_attributes(old: &File, new: &File) -> bool {
    let what = libc::COPYFILE_ACL | libc::COPYFILE_XATTR;
    // SAFETY: two open files, and no state.
    unsafe { libc::fcopyfile(old.as_raw_fd(), new.as_raw_fd(), std::ptr::null_mut(), what) == 0 }
}

/// Whether there are none to copy, but for those that the system gives each file.
#[cfg(not(target_vendor = "apple"))]
fn copy_attributes(old: &File, _: &File) -> bool {
    let mut names = [0u8; 4096];
    // SAFETY: the buffer is as long as it says.
    let length =
        unsafe { libc::flistxattr(old.as_raw_fd(), names.as_mut_ptr().cast(), names.len()) };
    match usize::try_from(length) {
        Ok(length) => names[..length]
            .split(|byte| *byte == 0)
            .all(|name| name.is_empty() || name.starts_with(b"security.")),
        Err(_) => io::Error::last_os_error().raw_os_error() == Some(libc::ENOTSUP),
    }
}

/// Puts the text into the file itself, and the old one back if that fails.
fn overwrite(mut file: File, new: &[u8]) -> io::Result<()> {
    let mut old = Vec::new();
    file.read_to_end(&mut old)?;
    let mut put = |text: &[u8]| {
        file.rewind()?;
        file.write_all(text)?;
        file.set_len(text.len() as u64)
    };
    put(new).inspect_err(|_| {
        let _ = put(&old);
    })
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
    use std::fs::Permissions;
    use std::os::unix::fs::{PermissionsExt, symlink};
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

    #[test]
    fn a_file_with_several_names_keeps_them() {
        let dir = dir("names");
        let (file, other) = (dir.join("a.rb"), dir.join("b.rb"));
        std::fs::write(&file, "old and long").unwrap();
        std::fs::hard_link(&file, &other).unwrap();

        correct(file.to_str().unwrap(), b"old and long", b"new").unwrap();
        assert_eq!(std::fs::read(&other).unwrap(), b"new");
        assert_eq!(std::fs::metadata(&file).unwrap().nlink(), 2);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(target_vendor = "apple")]
    #[test]
    fn a_corrected_file_keeps_its_attributes() {
        let dir = dir("attributes");
        let file = dir.join("a.rb");
        std::fs::write(&file, "old").unwrap();
        let xattr = |args: &[&str]| {
            let run = std::process::Command::new("/usr/bin/xattr")
                .args(args)
                .arg(&file)
                .output();
            String::from_utf8(run.unwrap().stdout).unwrap()
        };
        xattr(&["-w", "rustycop.test", "kept"]);

        correct(file.to_str().unwrap(), b"old", b"new").unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), b"new");
        assert_eq!(xattr(&["-p", "rustycop.test"]), "kept\n");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
