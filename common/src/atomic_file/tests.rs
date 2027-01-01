use super::*;
use std::io::Read;

fn names(directory: &Path) -> Vec<String> {
    let mut names = fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect::<Vec<_>>();
    names.sort();
    names
}

#[test]
fn a_write_creates_or_replaces_the_file_and_leaves_nothing_else() {
    let directory = tempfile::tempdir().unwrap();
    for write in [write, write_private] {
        let path = directory.path().join("settings.toml");
        write(&path, b"a much longer first version").unwrap();
        write(&path, b"second").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"second");
        assert_eq!(names(directory.path()), ["settings.toml"]);
        fs::remove_file(path).unwrap();
    }
}

#[test]
fn a_reader_of_the_old_file_still_reads_all_of_it() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("settings.toml");
    write(&path, b"the whole old file").unwrap();
    let mut reader = fs::File::open(&path).unwrap();
    write(&path, b"new").unwrap();
    let mut old = String::new();
    reader.read_to_string(&mut old).unwrap();
    assert_eq!(old, "the whole old file");
    assert_eq!(fs::read(&path).unwrap(), b"new");
}

#[test]
fn a_refused_replacement_keeps_what_was_there_and_removes_the_temporary_file() {
    let directory = tempfile::tempdir().unwrap();
    let occupied = directory.path().join("settings.toml");
    fs::create_dir(&occupied).unwrap();
    fs::write(occupied.join("kept"), b"original").unwrap();
    for write in [write, write_private] {
        assert!(write(&occupied, b"new").is_err());
        assert_eq!(fs::read(occupied.join("kept")).unwrap(), b"original");
        assert_eq!(names(directory.path()), ["settings.toml"]);
    }
}

#[cfg(windows)]
#[test]
fn a_file_locked_by_another_program_keeps_its_contents() {
    use std::os::windows::fs::OpenOptionsExt;

    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("connections.json");
    write_private(&path, b"original").unwrap();
    let locked = fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&path)
        .unwrap();
    assert!(write_private(&path, b"new").is_err());
    drop(locked);
    assert_eq!(fs::read(&path).unwrap(), b"original");
    assert_eq!(names(directory.path()), ["connections.json"]);
}

#[cfg(unix)]
mod unix {
    use super::*;
    use std::os::unix::fs::{PermissionsExt, symlink};

    fn mode(path: &Path) -> u32 {
        fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    fn set_mode(path: &Path, mode: u32) {
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
    }

    #[test]
    fn a_private_file_is_only_for_its_owner_even_when_the_old_one_was_not() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("connections.json");
        write_private(&path, b"new").unwrap();
        assert_eq!(mode(&path), 0o600);
        set_mode(&path, 0o644);
        write_private(&path, b"replaced").unwrap();
        assert_eq!(mode(&path), 0o600);
    }

    #[test]
    fn settings_keep_their_permissions_and_new_ones_get_the_usual() {
        let directory = tempfile::tempdir().unwrap();
        let usual = directory.path().join("usual");
        fs::write(&usual, b"").unwrap();
        let path = directory.path().join("settings.toml");
        write(&path, b"new").unwrap();
        assert_eq!(mode(&path), mode(&usual));
        // 0o666 has bits that a umask would take away.
        for kept in [0o600, 0o640, 0o666] {
            set_mode(&path, kept);
            write(&path, b"replaced").unwrap();
            assert_eq!(mode(&path), kept);
        }
    }

    #[test]
    fn a_linked_file_is_replaced_where_it_is_and_stays_linked() {
        let directory = tempfile::tempdir().unwrap();
        let elsewhere = tempfile::tempdir().unwrap();
        let target = elsewhere.path().join("settings.toml");
        fs::write(&target, b"old").unwrap();
        let link = directory.path().join("settings.toml");
        symlink(&target, &link).unwrap();
        write(&link, b"new").unwrap();
        assert!(link.is_symlink());
        assert_eq!(fs::read(&target).unwrap(), b"new");
        assert_eq!(names(elsewhere.path()), ["settings.toml"]);

        fs::remove_file(&target).unwrap();
        assert!(write(&link, b"own file").is_err());
        assert!(link.is_symlink());
    }
}
