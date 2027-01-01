//! Replaces a whole file in one step. A reader sees the old contents or the new ones, never a part
//! of them, and a file that cannot be replaced stays as it was. Only when the directory cannot be
//! synced afterwards is there an error although the new file is in place.
//!
//! On Windows the new file takes its access rules from its folder, like any new file there. Rules
//! set on the replaced file itself are not carried over.

#[cfg(test)]
mod tests;

use std::{
    fs,
    io::{self, Write},
    path::Path,
};

/// The permissions of the new file on Unix.
#[cfg_attr(not(unix), allow(dead_code))]
enum Access {
    OwnerOnly,
    Usual,
    Kept(fs::Permissions),
}

/// For settings. The file keeps its permissions, and a new one gets the usual permissions.
///
/// A link stays and the file behind it is replaced. A link that leads nowhere is an error.
pub fn write(path: &Path, contents: &[u8]) -> io::Result<()> {
    let old = match fs::symlink_metadata(path) {
        Ok(old) => old,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return replace(path, contents, Access::Usual);
        }
        Err(error) => return Err(error),
    };
    if !old.is_symlink() {
        return replace(path, contents, Access::Kept(old.permissions()));
    }
    let target = fs::canonicalize(path)?;
    let permissions = fs::metadata(&target)?.permissions();
    replace(&target, contents, Access::Kept(permissions))
}

/// For credentials and connections. On Unix only the owner can read the file afterwards, whatever
/// its permissions were before.
///
/// The new file takes the place of a link, and the file behind the link is not touched.
pub fn write_private(path: &Path, contents: &[u8]) -> io::Result<()> {
    replace(path, contents, Access::OwnerOnly)
}

#[cfg_attr(not(unix), allow(unused_variables))]
fn replace(path: &Path, contents: &[u8], access: Access) -> io::Result<()> {
    let directory = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    #[cfg(unix)]
    let opened_directory = fs::File::open(directory)?;

    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    // Kept permissions are set below, where the umask does not apply. Until then only the owner
    // can open the file.
    #[cfg(unix)]
    if !matches!(access, Access::Usual) {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    // `tempfile` picks the name and removes the file after an error. The standard library opens
    // and renames it, because on Windows it also handles long paths and an old file that another
    // program has open, unless that program forbids it.
    let mut temporary = tempfile::Builder::new().make_in(directory, |path| options.open(path))?;
    #[cfg(unix)]
    if let Access::Kept(permissions) = access {
        temporary.as_file().set_permissions(permissions)?;
    }
    temporary.write_all(contents)?;
    temporary.as_file().sync_all()?;
    fs::rename(temporary.path(), path)?;
    temporary.disable_cleanup(true);

    // The new file is in place. It survives a power loss once its directory is on disk too.
    #[cfg(unix)]
    match opened_directory.sync_all() {
        // Some network file systems cannot do this.
        Err(error) if error.kind() == io::ErrorKind::InvalidInput => {}
        result => result?,
    }
    Ok(())
}
