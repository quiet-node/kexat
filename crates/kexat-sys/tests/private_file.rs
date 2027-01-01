//! Which files and folders `open_private` opens. The set-up uses the standard library and the
//! system's own `mkfifo` and `chmod`. Entries of another owner are those of root, so the tests have to
//! run as another user.
#![cfg(test)]

use std::{
    fs::{self, File, Permissions},
    io::Read,
    os::unix::{
        fs::{PermissionsExt, symlink},
        net::UnixListener,
    },
    path::{Path, PathBuf},
    process::Command,
    sync::mpsc,
    thread,
    time::Duration,
};

use kexat_sys::{NotPrivate, PrivateKind, belongs_to_me, check_private, open_private};

const CONTENT: &[u8] = b"made-up content";

/// A folder of one test, which goes when the test ends.
struct Place(PathBuf);

impl Place {
    fn new(test: &str) -> Self {
        let name = format!("kexat-private-{}-{test}", std::process::id());
        let path = std::env::temp_dir().join(name);
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    fn file(&self, name: &str, mode: u32) -> PathBuf {
        let path = self.path(name);
        fs::write(&path, CONTENT).unwrap();
        set_mode(&path, mode);
        path
    }

    fn folder(&self, name: &str, mode: u32) -> PathBuf {
        let path = self.path(name);
        fs::create_dir(&path).unwrap();
        set_mode(&path, mode);
        path
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn set_mode(path: &Path, mode: u32) {
    fs::set_permissions(path, Permissions::from_mode(mode)).unwrap();
}

fn run(program: &str, arguments: &[&str], path: &Path) {
    let status = Command::new(program)
        .args(arguments)
        .arg(path)
        .status()
        .unwrap();
    assert!(status.success());
}

fn refusal(path: &Path, kind: PrivateKind) -> Option<NotPrivate> {
    open_private(path, kind).err()
}

#[test]
fn a_private_file_opens_and_can_be_read() {
    let place = Place::new("good-file");
    let mut file = open_private(&place.file("good", 0o600), PrivateKind::File).unwrap();
    let mut content = Vec::new();
    file.read_to_end(&mut content).unwrap();
    assert_eq!(content, CONTENT);
}

#[test]
fn a_private_folder_opens_whatever_is_in_it() {
    let place = Place::new("good-folder");
    let folder = place.folder("good", 0o700);
    assert_eq!(refusal(&folder, PrivateKind::Folder), None);
    // A folder inside raises the link count of its parent.
    fs::create_dir(folder.join("inner")).unwrap();
    assert_eq!(refusal(&folder, PrivateKind::Folder), None);
}

#[test]
fn every_other_mode_is_refused() {
    let place = Place::new("modes");
    for mode in [0o644, 0o640, 0o400, 0o700, 0o4600] {
        let file = place.file(&format!("file-{mode:o}"), mode);
        let refused = refusal(&file, PrivateKind::File);
        assert_eq!(refused, Some(NotPrivate::Mode), "{mode:o}");
    }
    for mode in [0o755, 0o750, 0o500, 0o600, 0o1700] {
        let folder = place.folder(&format!("folder-{mode:o}"), mode);
        let refused = refusal(&folder, PrivateKind::Folder);
        assert_eq!(refused, Some(NotPrivate::Mode), "{mode:o}");
    }
}

#[test]
fn a_file_that_denies_the_open_is_refused() {
    let place = Place::new("denied");
    let refused = refusal(&place.file("file", 0o000), PrivateKind::File);
    assert_eq!(refused, Some(NotPrivate::Open));
}

#[test]
fn an_entry_of_another_account_is_refused() {
    for (path, kind) in [
        ("/etc/passwd", PrivateKind::File),
        ("/usr", PrivateKind::Folder),
    ] {
        let refused = refusal(Path::new(path), kind);
        assert_eq!(refused, Some(NotPrivate::Owner), "{path}");
    }
}

#[test]
fn only_an_own_entry_belongs_to_this_user() {
    let place = Place::new("own");
    assert!(belongs_to_me(&fs::metadata(&place.0).unwrap()));
    assert!(!belongs_to_me(&fs::metadata("/usr").unwrap()));
}

#[test]
fn an_open_entry_gets_the_same_checks() {
    let place = Place::new("open-entry");
    let path = place.path("new");
    let file = File::create_new(&path).unwrap();
    for (mode, result) in [(0o644, Err(NotPrivate::Mode)), (0o600, Ok(()))] {
        set_mode(&path, mode);
        assert_eq!(check_private(&file, PrivateKind::File), result, "{mode:o}");
    }
    let as_folder = check_private(&file, PrivateKind::Folder);
    assert_eq!(as_folder, Err(NotPrivate::Kind));
}

#[test]
fn a_link_is_refused_even_when_its_target_is_good_or_missing() {
    let place = Place::new("links");
    for (name, target, kind) in [
        ("to-file", place.file("file", 0o600), PrivateKind::File),
        (
            "to-folder",
            place.folder("folder", 0o700),
            PrivateKind::Folder,
        ),
        ("to-nothing", place.path("nothing"), PrivateKind::File),
    ] {
        let link = place.path(name);
        symlink(target, &link).unwrap();
        assert_eq!(refusal(&link, kind), Some(NotPrivate::Open), "{name}");
    }
}

#[test]
fn a_file_with_two_names_is_refused_under_both() {
    let place = Place::new("two-names");
    let first = place.file("first", 0o600);
    let second = place.path("second");
    fs::hard_link(&first, &second).unwrap();
    assert_eq!(refusal(&first, PrivateKind::File), Some(NotPrivate::Links));
    assert_eq!(refusal(&second, PrivateKind::File), Some(NotPrivate::Links));
}

#[test]
fn an_entry_of_another_kind_is_refused() {
    let place = Place::new("kinds");
    // The modes are those of the kind that is asked for, so only the kind is wrong.
    let folder = place.folder("folder", 0o600);
    let file = place.file("file", 0o700);
    assert_eq!(refusal(&folder, PrivateKind::File), Some(NotPrivate::Kind));
    assert_eq!(refusal(&file, PrivateKind::Folder), Some(NotPrivate::Kind));

    // A socket does not open at all.
    let socket = place.path("socket");
    let _listener = UnixListener::bind(&socket).unwrap();
    set_mode(&socket, 0o600);
    assert_eq!(refusal(&socket, PrivateKind::File), Some(NotPrivate::Open));
}

#[test]
fn a_fifo_is_refused_without_waiting_for_a_writer() {
    let place = Place::new("fifo");
    let fifo = place.path("fifo");
    run("/usr/bin/mkfifo", &["-m", "600"], &fifo);
    for kind in [PrivateKind::File, PrivateKind::Folder] {
        let (sender, receiver) = mpsc::channel();
        let fifo = fifo.clone();
        // An open that waits would keep this thread for ever, so the test does not wait for its end.
        thread::spawn(move || sender.send(refusal(&fifo, kind)));
        let refused = receiver.recv_timeout(Duration::from_secs(20)).unwrap();
        assert_eq!(refused, Some(NotPrivate::Kind), "{kind:?}");
    }
}

#[test]
fn a_missing_entry_and_a_read_error_are_told_apart() {
    let place = Place::new("missing");
    let missing = place.path("missing");
    let below_a_file = place.file("file", 0o600).join("entry");
    for kind in [PrivateKind::File, PrivateKind::Folder] {
        assert_eq!(refusal(&missing, kind), Some(NotPrivate::Missing));
        let failed = refusal(&below_a_file, kind);
        assert_eq!(failed, Some(NotPrivate::Unreadable));
    }
}

#[cfg(target_os = "macos")]
#[test]
fn an_access_list_is_refused_until_it_is_removed() {
    let place = Place::new("access-list");
    for (path, kind) in [
        (place.file("file", 0o600), PrivateKind::File),
        (place.folder("folder", 0o700), PrivateKind::Folder),
    ] {
        run("/bin/chmod", &["+a", "everyone allow read"], &path);
        assert_eq!(
            refusal(&path, kind),
            Some(NotPrivate::AccessList),
            "{kind:?}"
        );
        // The repair that ADR 0008 names.
        run("/bin/chmod", &["-h", "-N"], &path);
        assert_eq!(refusal(&path, kind), None, "{kind:?}");
    }
}

#[cfg(target_os = "macos")]
#[test]
fn a_new_file_that_takes_over_an_access_list_is_refused() {
    let place = Place::new("inherited-list");
    let folder = place.folder("folder", 0o700);
    run(
        "/bin/chmod",
        &["+a", "everyone allow read,file_inherit"],
        &folder,
    );
    let path = folder.join("new");
    let file = File::create_new(&path).unwrap();
    set_mode(&path, 0o600);
    let refused = check_private(&file, PrivateKind::File);
    assert_eq!(refused, Err(NotPrivate::AccessList));
    assert_eq!(
        refusal(&path, PrivateKind::File),
        Some(NotPrivate::AccessList)
    );
    run("/bin/chmod", &["-h", "-N"], &path);
    assert_eq!(check_private(&file, PrivateKind::File), Ok(()));
    assert_eq!(refusal(&path, PrivateKind::File), None);
}
