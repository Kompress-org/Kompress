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

#[cfg(windows)]
#[test]
fn a_path_over_the_windows_limit_is_replaced_like_any_other() {
    let directory = tempfile::tempdir().unwrap();
    let mut deep = directory.path().to_path_buf();
    while deep.as_os_str().len() < 300 {
        deep.push("a-folder-with-a-long-name");
    }
    fs::create_dir_all(&deep).unwrap();
    let path = deep.join("settings.toml");
    for write in [write, write_private] {
        write(&path, b"a much longer first version").unwrap();
        write(&path, b"second").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"second");
        assert_eq!(names(&deep), ["settings.toml"]);
    }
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
    fn a_private_write_replaces_a_link_and_leaves_the_file_behind_it() {
        let directory = tempfile::tempdir().unwrap();
        let elsewhere = tempfile::tempdir().unwrap();
        let target = elsewhere.path().join("connections.json");
        fs::write(&target, b"old").unwrap();
        set_mode(&target, 0o640);
        let link = directory.path().join("connections.json");
        symlink(&target, &link).unwrap();
        write_private(&link, b"new").unwrap();
        assert!(!link.is_symlink());
        assert_eq!(fs::read(&link).unwrap(), b"new");
        assert_eq!(mode(&link), 0o600);
        assert_eq!(fs::read(&target).unwrap(), b"old");
        assert_eq!(mode(&target), 0o640);

        fs::remove_file(&link).unwrap();
        symlink(elsewhere.path().join("missing"), &link).unwrap();
        write_private(&link, b"new").unwrap();
        assert!(!link.is_symlink());
        assert_eq!(fs::read(&link).unwrap(), b"new");
        assert_eq!(names(elsewhere.path()), ["connections.json"]);
    }

    #[test]
    fn settings_keep_their_links_and_the_file_behind_them_is_replaced() {
        let directory = tempfile::tempdir().unwrap();
        let elsewhere = directory.path().join("elsewhere");
        fs::create_dir(&elsewhere).unwrap();
        let target = elsewhere.join("settings.toml");
        fs::write(&target, b"old").unwrap();
        // 0o666 has bits that a umask would take away.
        set_mode(&target, 0o666);
        // One absolute link to a relative one, which starts at its own folder.
        let inner = elsewhere.join("link");
        symlink("settings.toml", &inner).unwrap();
        let link = directory.path().join("settings.toml");
        symlink(&inner, &link).unwrap();
        write(&link, b"new").unwrap();
        assert!(link.is_symlink() && inner.is_symlink());
        assert_eq!(fs::read(&target).unwrap(), b"new");
        assert_eq!(mode(&target), 0o666);
        assert_eq!(names(directory.path()), ["elsewhere", "settings.toml"]);
        assert_eq!(names(&elsewhere), ["link", "settings.toml"]);
    }

    #[test]
    fn a_settings_link_that_leads_nowhere_is_an_error_and_stays() {
        let directory = tempfile::tempdir().unwrap();
        let link = directory.path().join("settings.toml");
        // The first target is missing, the second is the link itself.
        for target in [directory.path().join("missing"), link.clone()] {
            symlink(&target, &link).unwrap();
            assert!(write(&link, b"new").is_err());
            assert_eq!(fs::read_link(&link).unwrap(), target);
            assert_eq!(names(directory.path()), ["settings.toml"]);
            fs::remove_file(&link).unwrap();
        }
    }
}
