//! Replaces a whole file in one step. A reader sees the old contents or the new ones, never a part
//! of them, and a file that cannot be replaced stays as it was. Only when the directory cannot be
//! synced afterwards is there an error although the new file is in place.

#[cfg(test)]
mod tests;

use std::{
    fs,
    io::{self, Write},
    path::Path,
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

/// For credentials and connections. On Unix only the owner can read the file afterwards, whatever
/// its permissions were before.
pub fn write_private(path: &Path, contents: &[u8]) -> io::Result<()> {
    replace(path, contents, Access::OwnerOnly)
}

fn replace(path: &Path, contents: &[u8], access: Access) -> io::Result<()> {
    // Through a link, the file it points to is replaced and the link stays. A broken link is an
    // error, because its file may only be away with its disk.
    let linked = if path.is_symlink() {
        Some(fs::canonicalize(path)?)
    } else {
        None
    };
    let path = linked.as_deref().unwrap_or(path);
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
            // Asks for what any new file asks for. The umask of the user still applies.
            Err(error) if error.kind() == io::ErrorKind::NotFound => tempfile::Builder::new()
                .permissions(fs::Permissions::from_mode(0o666))
                .tempfile_in(directory),
            Err(error) => Err(error),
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
