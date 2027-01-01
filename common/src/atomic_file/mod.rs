//! Replaces a whole file in one step. A reader sees the old contents or the new ones, never a part
//! of them, and a file that cannot be replaced stays as it was. Only when the directory cannot be
//! synced afterwards is there an error although the new file is in place.
//!
//! When the path is a link, the new file takes the place of the link and the file behind it is not
//! touched. Only `write_through_link` keeps the link and replaces the file behind it.

#[cfg(test)]
mod tests;

use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

enum Access {
    OwnerOnly,
    Inherited,
}

/// For settings. The file keeps its permissions, and a new one gets the usual permissions.
pub fn write(path: &Path, contents: &[u8]) -> io::Result<()> {
    replace(path, contents, Access::Inherited)
}

/// Like `write`, for settings that the user may keep elsewhere and link to. A link whose file does
/// not exist yet creates it.
pub fn write_through_link(path: &Path, contents: &[u8]) -> io::Result<()> {
    write(&follow_links(path)?, contents)
}

/// For credentials and connections. On Unix only the owner can read the file afterwards, whatever
/// its permissions were before.
pub fn write_private(path: &Path, contents: &[u8]) -> io::Result<()> {
    replace(path, contents, Access::OwnerOnly)
}

fn replace(path: &Path, contents: &[u8], access: Access) -> io::Result<()> {
    #[cfg(windows)]
    let path = &without_length_limit(path)?;
    let directory = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    #[cfg(unix)]
    let opened_directory = fs::File::open(directory)?;

    let mut temporary = create(path, directory, access)?;
    temporary.write_all(contents)?;
    temporary.as_file().sync_all()?;
    persist(temporary, path)?;

    // The new file is in place. It survives a power loss once its directory is on disk too.
    #[cfg(unix)]
    match opened_directory.sync_all() {
        // Some network file systems cannot do this.
        Err(error) if error.kind() == io::ErrorKind::InvalidInput => {}
        result => result?,
    }
    Ok(())
}

/// The file that opening `path` reaches, or would create.
fn follow_links(path: &Path) -> io::Result<PathBuf> {
    let mut path = path.to_path_buf();
    // The limit is for links that lead back to themselves. Linux follows 40 as well.
    for _ in 0..=40 {
        if !path.is_symlink() {
            return Ok(path);
        }
        // A relative target starts at the folder of its link.
        let target = fs::read_link(&path)?;
        path.pop();
        path.push(target);
    }
    Err(io::Error::other("Too many symbolic links"))
}

/// Windows ends a path at 260 characters unless it starts with `\\?\`. The standard library adds
/// that to long paths by itself, `tempfile` does not.
#[cfg(windows)]
fn without_length_limit(path: &Path) -> io::Result<PathBuf> {
    use std::ffi::OsString;
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use std::path::{Component, Prefix};

    let path = std::path::absolute(path)?;
    let (start, skipped) = match path.components().next() {
        Some(Component::Prefix(prefix)) => match prefix.kind() {
            Prefix::Disk(_) => (r"\\?\", 0),
            // \\server\share becomes \\?\UNC\server\share
            Prefix::UNC(..) => (r"\\?\UNC\", 2),
            _ => return Ok(path),
        },
        _ => return Ok(path),
    };
    let rest = path.as_os_str().encode_wide().skip(skipped).collect::<Vec<_>>();
    let mut long = OsString::from(start);
    long.push(OsString::from_wide(&rest));
    Ok(long.into())
}

/// The temporary file has its final permissions before anything is written into it.
#[cfg(unix)]
fn create(path: &Path, directory: &Path, access: Access) -> io::Result<NamedTempFile> {
    use std::os::unix::fs::PermissionsExt;

    match access {
        Access::OwnerOnly => NamedTempFile::new_in(directory),
        Access::Inherited => match fs::metadata(path) {
            Ok(old) => {
                let temporary = NamedTempFile::new_in(directory)?;
                temporary.as_file().set_permissions(old.permissions())?;
                Ok(temporary)
            }
            // Nothing is there, or a link that leads nowhere. Asks for what any new file asks for,
            // and the umask of the user still applies.
            Err(_) => tempfile::Builder::new()
                .permissions(fs::Permissions::from_mode(0o666))
                .tempfile_in(directory),
        },
    }
}

/// Windows has no permission bits. A new file takes its access rules from its folder.
#[cfg(not(unix))]
fn create(_path: &Path, directory: &Path, _access: Access) -> io::Result<NamedTempFile> {
    NamedTempFile::new_in(directory)
}

#[cfg(not(windows))]
fn persist(temporary: NamedTempFile, path: &Path) -> io::Result<()> {
    temporary.persist(path)?;
    Ok(())
}

#[cfg(windows)]
fn persist(temporary: NamedTempFile, path: &Path) -> io::Result<()> {
    let refused = match temporary.persist(path) {
        Ok(_) => return Ok(()),
        Err(refused) => refused,
    };
    if refused.error.kind() != io::ErrorKind::PermissionDenied {
        return Err(refused.error);
    }
    // Windows refuses this while the old file is open, for example during a virus scan. The
    // standard library then tries a newer call that `tempfile` does not use.
    let (_file, kept) = refused.file.keep()?;
    let renamed = fs::rename(&kept, path);
    if renamed.is_err() {
        let _ = fs::remove_file(&kept);
    }
    renamed
}
