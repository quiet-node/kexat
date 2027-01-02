//! Every name, username and password here is made up.

use std::{
    env, fs,
    io::{self, BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
};

use kexat_sys::monotonic_now;

use super::*;
use crate::{
    database::tests::{alone, limited_child},
    folder::{
        DATABASE,
        tests::{
            CHILD_FOLDER, Place, child, ends_after, flipped, holds, open_in_steps, open_known,
            set_mode,
        },
    },
};

/// The texts that no file may hold in the clear. They repeat in a long field, so that a page shows one
/// wherever it begins.
const NAME: &str = "made-up canary name;";
const USERNAME: &str = "made-up canary username;";
const PASSWORD: &[u8] = b"made-up canary password;";

/// The name, the username and the password of a saved login.
type Login = (String, Option<String>, Vec<u8>);

/// The write-ahead log of the vault of the place.
fn log(place: &Place) -> PathBuf {
    place.vault().join("vault.db-wal")
}

/// Opens the vault of the place. A failure names the line of the test that asked for it, the step, and on
/// Linux the locked memory of the process, whose limit all tests in it share.
#[track_caller]
fn opened(place: &Place) -> OpenVault {
    match open_in_steps(&place.vault()) {
        Ok(vault) => vault,
        Err((step, error)) => {
            let status = fs::read_to_string("/proc/self/status").unwrap_or_default();
            let locked = status.lines().find(|line| line.starts_with("VmLck"));
            panic!("{step}: {error:?}, {locked:?}")
        }
    }
}

/// Runs SQL that Kexat never runs on an open vault.
fn run(vault: &OpenVault, sql: &str) {
    let database = &vault.store.database;
    database.read(|db| db.execute_batch(sql)).unwrap();
}

/// The number of rows, whatever they hold.
fn count(vault: &OpenVault) -> Result<u32, StoreError> {
    let database = &vault.store.database;
    database.read(|db| db.query_one("SELECT count(*) FROM login", (), |row| row.get(0)))
}

/// Calls `action` with the key of the values of this vault.
fn with_key<T>(vault: &OpenVault, action: impl FnOnce(&ValueKey<'_>) -> T) -> T {
    let mut bytes = [0; KEY_LENGTH];
    let vault_id = vault.store.vault().unwrap().vault_id;
    let master_key = borrowed(&vault.master_key).unwrap();
    action(&derive_value_key(&master_key, vault_id, &mut bytes).unwrap())
}

/// Every saved login, sorted by its name. It opens each one at the place that its row names.
fn saved(vault: &OpenVault) -> Vec<Login> {
    let database = &vault.store.database;
    let rows: Vec<([u8; 16], [u8; 16], Vec<u8>)> = database
        .read(|db| {
            db.prepare("SELECT item_id, version_id, sealed FROM login")?
                .query_map((), |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
                .collect()
        })
        .unwrap();
    let mut logins: Vec<Login> = with_key(vault, |key| {
        rows.into_iter()
            .map(|(item_id, version_id, mut sealed)| {
                let place = ValuePlace {
                    item_id: ItemId::from_bytes(item_id).unwrap(),
                    version_id: VersionId::from_bytes(version_id).unwrap(),
                };
                let opened = open_value(key, &place, &mut sealed).unwrap();
                let login = LoginPayload::decode(RecordKind::Login, &opened).unwrap();
                (
                    login.name.to_owned(),
                    login.username.map(str::to_owned),
                    login.password.unwrap().expose().to_vec(),
                )
            })
            .collect()
    });
    logins.sort();
    logins
}

/// A login as [`saved`] gives it. No username is the empty text.
fn login(name: &str, username: &str, password: &[u8]) -> Login {
    let username = Some(username.to_owned()).filter(|text| !text.is_empty());
    (name.to_owned(), username, password.to_vec())
}

#[test]
fn a_saved_login_is_there_after_a_new_open() {
    let place = Place::with_vault("login-saved");
    let longest = "x".repeat(65_536);
    // The login that a test of `kexatd` follows from a connection to `add_login`. Each pair of bytes is
    // there once, so that a cut, a shift or a repeat shows.
    let whole: Vec<u8> = (0x4000_u16..0x4200).flat_map(u16::to_be_bytes).collect();
    let mut expected = Vec::new();
    let mut ids = Vec::new();
    let cases: [(&str, &str, &[u8]); 9] = [
        ("made-up name", "made-up username", b"first"),
        // The same name with another username, and without one.
        ("made-up name", "other username", b"second"),
        ("made-up name", "", b"third"),
        // The same username with another name.
        ("other name", "made-up username", b"first"),
        // The same letters in another case, and the same text divided in another way.
        ("Made-up name", "made-up username", b"first"),
        ("made-up namem", "ade-up username", b"first"),
        // A password is bytes, and no text.
        ("名前", "é", b"\0\xff"),
        ("made-up whole name", "made-up whole username", &whole),
        (&longest, &longest, longest.as_bytes()),
    ];
    for (name, username, password) in cases {
        let mut vault = opened(&place);
        ids.push(vault.add_login(name, username, password).unwrap());
        vault.store.close().unwrap();
        expected.push(login(name, username, password));
        expected.sort();
        assert!(saved(&opened(&place)) == expected, "{}", ids.len());
    }

    // The id that comes back is the one of the row. The version has an id of its own.
    let vault = opened(&place);
    for id in ids {
        let sql = "SELECT count(*) FROM login WHERE item_id = ?1 AND version_id <> item_id";
        let found = vault
            .store
            .database
            .read(|db| db.query_one(sql, [id.as_bytes()], |row| row.get::<_, u32>(0)));
        assert_eq!(found, Ok(1));
    }
}

#[test]
fn the_same_name_and_username_are_refused() {
    let place = Place::with_vault("login-exists");
    let mut expected = Vec::new();
    for (name, username) in [("made-up name", "made-up username"), ("made-up name", "")] {
        let mut vault = opened(&place);
        vault.add_login(name, username, b"first").unwrap();
        expected.push(login(name, username, b"first"));
        expected.sort();
        for password in [&b"first"[..], b"second"] {
            let refused = vault.add_login(name, username, password);
            assert_eq!(refused, Err(StoreError::LoginExists));
        }
        vault.store.close().unwrap();
        let mut vault = opened(&place);
        let refused = vault.add_login(name, username, b"third");
        assert_eq!(refused, Err(StoreError::LoginExists));
        // A refusal leaves the vault in use.
        assert!(saved(&vault) == expected);
    }
}

/// Inserts a login that is sealed for its row. It leaves the row in the log, which a save empties.
fn insert_sealed(vault: &OpenVault, login: &LoginPayload<'_>) {
    let (item_id, version_id) = ([1_u8; 16], [2_u8; 16]);
    let place = ValuePlace {
        item_id: ItemId::from_bytes(item_id).unwrap(),
        version_id: VersionId::from_bytes(version_id).unwrap(),
    };
    let sealed = with_key(vault, |key| seal(key, &place, login).unwrap());
    let sql = "INSERT INTO login VALUES (?1, ?2, ?3)";
    let row = (item_id, version_id, sealed.expose());
    let database = &vault.store.database;
    database.read(|db| db.execute(sql, row)).unwrap();
}

/// No save writes an empty username, but the layout has one.
#[test]
fn an_empty_username_of_a_saved_login_equals_none() {
    let place = Place::with_vault("login-empty-username");
    let mut vault = opened(&place);
    let payload = LoginPayload {
        name: "made-up name",
        password: None,
        username: Some(""),
    };
    insert_sealed(&vault, &payload);
    let refused = vault.add_login("made-up name", "", b"made up");
    assert_eq!(refused, Err(StoreError::LoginExists));
}

#[test]
fn a_field_that_cannot_be_saved_changes_nothing() {
    let place = Place::with_vault("login-field");
    let long = "x".repeat(65_537);
    let mut vault = opened(&place);
    let cases: [(&str, &str, &[u8]); 5] = [
        ("", "made-up username", b"made up"),
        ("made-up name", "made-up username", b""),
        (&long, "made-up username", b"made up"),
        ("made-up name", &long, b"made up"),
        ("made-up name", "made-up username", long.as_bytes()),
    ];
    for (name, username, password) in cases {
        let refused = vault.add_login(name, username, password);
        assert_eq!(refused, Err(StoreError::Storage));
    }
    assert!(saved(&vault).is_empty());
}

/// Whoever can write the database cannot give a saved login another place, and a row that is no login
/// is never passed over: it can be the equal one.
#[test]
fn a_changed_row_ends_every_save() {
    alone("login::tests::a_changed_row_ends_every_save", || {
        let ids = "x'07070707070707070707070707070707'";
        for change in [
            format!("UPDATE login SET item_id = {ids}"),
            format!("UPDATE login SET version_id = {ids}"),
            format!("INSERT INTO login SELECT {ids}, version_id, sealed FROM login"),
            "UPDATE login SET item_id = x''".to_owned(),
            "UPDATE login SET item_id = zeroblob(16)".to_owned(),
            "UPDATE login SET item_id = zeroblob(17)".to_owned(),
            "UPDATE login SET version_id = x''".to_owned(),
            "UPDATE login SET version_id = zeroblob(16)".to_owned(),
            "UPDATE login SET sealed = x''".to_owned(),
            "UPDATE login SET sealed = zeroblob(100)".to_owned(),
            "UPDATE login SET sealed = zeroblob(1048618)".to_owned(),
            "UPDATE login SET sealed = substr(sealed, 1, length(sealed) - 1)".to_owned(),
        ] {
            let place = Place::with_vault("login-row");
            let mut vault = opened(&place);
            vault
                .add_login("made-up name", "made-up username", b"made up")
                .unwrap();
            run(
                &vault,
                &format!("PRAGMA ignore_check_constraints = ON; {change}"),
            );
            let before = count(&vault);
            let refused = vault.add_login("other name", "", b"made up");
            assert_eq!(refused, Err(StoreError::Damaged), "{change}");
            assert_eq!(count(&vault), before, "{change}");
            // The list does not leave it out either.
            let listed = vault.list_logins(None, 100);
            assert_eq!(listed, Err(StoreError::Damaged), "{change}");
        }
    });
}

/// Saves a login so long that its value takes several pages, and gives back the content of the
/// database. The value has every page after the first three.
fn save_long(place: &Place) -> Vec<u8> {
    let mut vault = opened(place);
    vault
        .add_login("made-up name", "made-up username", &[b'x'; 20_000])
        .unwrap();
    vault.store.close().unwrap();
    let whole = fs::read(place.vault().join(DATABASE)).unwrap();
    assert!(whole.len() >= 7 * 4096);
    whole
}

/// The content with one changed byte in a page of the long value.
fn damaged(whole: &[u8]) -> [(&'static str, Vec<u8>); 3] {
    [
        ("the last page", 2000),
        ("a middle page", 10_000),
        // It is the last 64 bytes of a page.
        ("an authentication code", 10),
    ]
    .map(|(case, distance)| (case, flipped(whole, whole.len().saturating_sub(distance))))
}

/// An open unseals no login, but it checks every page (SA/S-25). `refuses` compares the database and
/// the log with what they were. The log holds none of the damaged pages.
#[test]
fn a_vault_with_a_damaged_page_of_a_login_does_not_open() {
    let place = Place::with_vault("login-open");
    let whole = save_long(&place);
    let without = |end: usize| whole[..whole.len().saturating_sub(end)].to_vec();
    let mut pages: Vec<&[u8]> = whole.chunks(4096).collect();
    // Two pages in the middle of the value. Both are authentic, each at its own place.
    pages.swap(4, 5);
    let others = [
        ("the page of the rows", flipped(&whole, 2 * 4096 + 2000)),
        ("two swapped pages", pages.concat()),
        ("a page without its end", without(16)),
        ("no last page", without(4096)),
        ("no page after the rows", whole[..3 * 4096].to_vec()),
    ];
    let cases: Vec<_> = damaged(&whole).into_iter().chain(others).collect();
    let file = place.vault().join(DATABASE);
    for has_log in [false, true] {
        fs::write(&file, &whole).unwrap();
        let vault = opened(&place);
        assert_eq!(saved(&vault).len(), 1);
        if has_log {
            run(&vault, "UPDATE vault SET key_epoch = 2");
        }
        drop(vault);
        assert_eq!(fs::read(log(&place)).unwrap().is_empty(), !has_log);
        for (case, bytes) in &cases {
            fs::write(&file, bytes).unwrap();
            place.refuses(
                StoreError::Damaged,
                &format!("{case}, with a log: {has_log}"),
            );
        }
    }
    fs::write(&file, &whole).unwrap();
    assert_eq!(saved(&opened(&place)).len(), 1);
}

/// SQLCipher can give zeros for a damaged page without an error, and the last page of a long value is
/// such a place. Here the damage comes after the open, so the save has to find it.
#[test]
fn a_damaged_page_of_a_login_ends_the_save() {
    let place = Place::with_vault("login-page");
    let whole = save_long(&place);
    let file = place.vault().join(DATABASE);
    for (case, bytes) in damaged(&whole) {
        for (name, username) in [("made-up name", "made-up username"), ("other name", "")] {
            fs::write(&file, &whole).unwrap();
            let mut vault = opened(&place);
            // The open has read every page, and SQLite reads one again only when it keeps none.
            run(&vault, "PRAGMA shrink_memory");
            // In place, so that SQLite sees it.
            fs::write(&file, &bytes).unwrap();
            let refused = vault.add_login(name, username, b"made up");
            assert_eq!(refused, Err(StoreError::Damaged), "{case}");
            // The connection is closed, so no later call gets further.
            assert_eq!(count(&vault), Err(StoreError::Damaged), "{case}");
            drop(vault);
            assert!(fs::read(&file).unwrap() == bytes, "{case}");
        }
    }
}

#[test]
fn a_damaged_page_of_a_login_ends_the_list() {
    let place = Place::with_vault("login-list-page");
    let whole = save_long(&place);
    let file = place.vault().join(DATABASE);
    for (case, bytes) in damaged(&whole) {
        fs::write(&file, &whole).unwrap();
        let vault = opened(&place);
        // Both as in the test before.
        run(&vault, "PRAGMA shrink_memory");
        fs::write(&file, &bytes).unwrap();
        let listed = vault.list_logins(None, 100);
        assert_eq!(listed, Err(StoreError::Damaged), "{case}");
        assert_eq!(count(&vault), Err(StoreError::Damaged), "{case}");
    }
}

/// The names and the usernames of a part of the list, and whether more follows.
fn texts(part: &(Vec<LoginEntry>, bool)) -> (Vec<(&str, &str)>, bool) {
    let entries = part.0.iter();
    let texts = entries.map(|entry| (entry.name.as_str(), entry.username.as_str()));
    (texts.collect(), part.1)
}

#[test]
fn the_list_gives_each_login_once_in_parts_of_any_size() {
    let place = Place::with_vault("login-list");
    let mut vault = opened(&place);
    assert_eq!(vault.list_logins(None, 100), Ok((vec![], false)));
    let long = "x".repeat(256);
    let mut expected = [
        ("one name", "first"),
        ("one name", "second"),
        ("one name", ""),
        (&*long, &*long),
        ("sign \u{202e}", "\u{200b}"),
        ("last", "first"),
        ("made-up canary name;", "made-up canary username;"),
    ];
    for (name, username) in expected {
        vault.add_login(name, username, PASSWORD).unwrap();
    }
    expected.sort_unstable();
    for most in 1..=8 {
        let (mut after, mut all) = (None, Vec::new());
        loop {
            let (entries, more) = vault.list_logins(after, most).unwrap();
            assert!(
                entries
                    .iter()
                    .all(|entry| after < Some(*entry.item_id.as_bytes()))
            );
            all.extend(entries);
            after = all.last().map(|entry| *entry.item_id.as_bytes());
            // A part that is not the last one is full.
            assert_eq!(more, all.len() < expected.len());
            if !more {
                break;
            }
            assert!(all.len().is_multiple_of(most));
        }
        assert!(all.is_sorted_by(|one, next| one.item_id.as_bytes() < next.item_id.as_bytes()));
        let all = (all, false);
        let (mut all, _) = texts(&all);
        all.sort_unstable();
        assert_eq!(all, expected);
    }
    // The id to go on from can be any 16 bytes.
    assert_eq!(
        vault.list_logins(Some([0xFF; 16]), 100),
        Ok((vec![], false))
    );
    assert_eq!(vault.list_logins(Some([0; 16]), 100).unwrap().0.len(), 7);
    drop(vault);
    assert_no_canary(&place);
}

/// The layout also has an empty username, and a login without a password.
#[test]
fn the_list_shows_an_absent_username_as_an_empty_one() {
    for username in [None, Some("")] {
        let place = Place::with_vault("login-list-username");
        let vault = opened(&place);
        let payload = LoginPayload {
            name: "made-up name",
            password: None,
            username,
        };
        insert_sealed(&vault, &payload);
        let listed = vault.list_logins(None, 100).unwrap();
        assert_eq!(texts(&listed), (vec![("made-up name", "")], false));
    }
}

/// What the search found, for a comparison: the usernames, and the password of a single login.
/// More logins than asked for are no username and no password.
type Found = Option<(Vec<String>, Option<Vec<u8>>)>;

/// Searches with room for three usernames.
fn search(vault: &OpenVault, name: &str, username: Option<&str>) -> Result<Found, StoreError> {
    let username = username.map(str::as_bytes);
    Ok(match vault.find_by_name(name.as_bytes(), username, 3)? {
        FoundLogin::None => None,
        FoundLogin::One { username, password } => {
            Some((vec![username], Some(password.expose().to_vec())))
        }
        FoundLogin::Several(usernames) => Some((usernames, None)),
    })
}

/// A single login as [`search`] gives it.
fn one(username: &str, password: &[u8]) -> Result<Found, StoreError> {
    Ok(Some((vec![username.to_owned()], Some(password.to_vec()))))
}

#[test]
fn the_search_gives_a_password_only_for_a_single_login() {
    let place = Place::with_vault("login-search-name");
    let mut vault = opened(&place);
    assert_eq!(search(&vault, "one", None), Ok(None));
    // A password can be any bytes.
    for (name, username, password) in [
        ("one", "first", &b"made up \xFF\0 "[..]),
        ("none", "", PASSWORD),
        ("two", "first", b"made up 1"),
        ("two", "", b"made up 2"),
        ("four", "first", b"made up 3"),
        ("four", "second", b"made up 4"),
        ("four", "third", b"made up 5"),
    ] {
        vault.add_login(name, username, password).unwrap();
    }
    // Several usernames come in the order of the list.
    let listed = |vault: &OpenVault, name: &str| -> Result<Found, StoreError> {
        let (entries, _) = vault.list_logins(None, 100)?;
        let entries = entries.into_iter().filter(|entry| entry.name == name);
        Ok(Some((entries.map(|entry| entry.username).collect(), None)))
    };
    // No username in the search is any username, and an empty one is the login without one.
    assert_eq!(
        search(&vault, "one", None),
        one("first", b"made up \xFF\0 ")
    );
    assert_eq!(
        search(&vault, "one", Some("first")),
        one("first", b"made up \xFF\0 ")
    );
    assert_eq!(search(&vault, "none", None), one("", PASSWORD));
    assert_eq!(search(&vault, "none", Some("")), one("", PASSWORD));
    assert_eq!(search(&vault, "two", None), listed(&vault, "two"));
    assert_eq!(
        search(&vault, "two", Some("first")),
        one("first", b"made up 1")
    );
    assert_eq!(search(&vault, "two", Some("")), one("", b"made up 2"));
    // As many as there is room for, and then one and two more.
    assert_eq!(search(&vault, "four", None), listed(&vault, "four"));
    for username in ["", "fifth"] {
        vault.add_login("four", username, b"made up 6").unwrap();
        assert_eq!(search(&vault, "four", None), Ok(Some((vec![], None))));
    }
    assert_eq!(
        search(&vault, "four", Some("second")),
        one("second", b"made up 4")
    );
    // Both have to be equal byte for byte.
    for (name, username) in [
        ("One", None),
        ("one ", None),
        ("on", None),
        ("", None),
        ("one", Some("")),
        ("one", Some("First")),
        ("none", Some("first")),
    ] {
        assert_eq!(
            search(&vault, name, username),
            Ok(None),
            "{name:?} {username:?}"
        );
    }
    let no_text = vault.find_by_name(b"one\xFF", None, 3);
    assert!(matches!(no_text, Ok(FoundLogin::None)));
    drop(vault);
    assert_no_canary(&place);
}

/// Only a search with a username can end before it gets to the damaged login (ADR 0060, amendment
/// "`reveal` in 0.0.1", point 5).
#[test]
fn a_damaged_login_ends_the_search_that_meets_it() {
    for (id, behind) in [(format!("{:032X}", 1), false), ("FF".repeat(16), true)] {
        let place = Place::with_vault("login-search-row");
        let mut vault = opened(&place);
        vault
            .add_login("made-up name", "first", b"made up")
            .unwrap();
        // It does not open under another id. No random id comes before the one or after the other.
        run(
            &vault,
            &format!("INSERT INTO login SELECT x'{id}', version_id, sealed FROM login"),
        );
        let found = search(&vault, "made-up name", Some("first"));
        let expected = if behind {
            one("first", b"made up")
        } else {
            Err(StoreError::Damaged)
        };
        assert_eq!(found, expected, "{id}");
        for (name, username) in [("made-up name", None), ("other", None), ("other", Some(""))] {
            let found = search(&vault, name, username);
            assert_eq!(found, Err(StoreError::Damaged), "{id} {name} {username:?}");
        }
    }
}

/// No save writes such a login, but the layout has it.
#[test]
fn a_login_without_a_password_counts_as_damaged() {
    let place = Place::with_vault("login-search-no-password");
    let vault = opened(&place);
    let payload = LoginPayload {
        name: "made-up name",
        password: None,
        username: None,
    };
    insert_sealed(&vault, &payload);
    assert_eq!(
        search(&vault, "made-up name", None),
        Err(StoreError::Damaged)
    );
    assert_eq!(search(&vault, "other", None), Ok(None));
}

#[test]
fn a_damaged_page_of_a_login_ends_the_search() {
    let place = Place::with_vault("login-search-page");
    let whole = save_long(&place);
    let file = place.vault().join(DATABASE);
    for (case, bytes) in damaged(&whole) {
        fs::write(&file, &whole).unwrap();
        let vault = opened(&place);
        // Both as in the test of a save.
        run(&vault, "PRAGMA shrink_memory");
        fs::write(&file, &bytes).unwrap();
        let found = search(&vault, "made-up name", Some("made-up username"));
        assert_eq!(found, Err(StoreError::Damaged), "{case}");
    }
}

/// Prints how long the whole list takes with 1,000 logins, in parts of 100, and sets no limit.
#[test]
fn the_time_of_a_list_with_many_logins_is_printed() {
    let place = Place::with_vault("login-list-many");
    let mut vault = opened(&place);
    let mut buffer = SecretBuf::new(KEY_LENGTH).unwrap();
    let key = vault.value_key(&mut buffer).unwrap();
    let insert = |db: &rusqlite::Transaction<'_>| -> Result<(), StoreError> {
        for number in 0..1_000 {
            let place = ValuePlace {
                item_id: ItemId::from_bytes(random_id()?).unwrap(),
                version_id: VersionId::from_bytes(random_id()?).unwrap(),
            };
            let name = format!("{NAME}{number:04}");
            let payload = LoginPayload {
                name: &name,
                password: Some(BorrowedSecret::new(PASSWORD)),
                username: Some(USERNAME),
            };
            let sealed = seal(&key, &place, &payload)?;
            let ids = (place.item_id.as_bytes(), place.version_id.as_bytes());
            let row = (ids.0, ids.1, sealed.expose());
            db.execute("INSERT INTO login VALUES (?1, ?2, ?3)", row)
                .unwrap();
        }
        Ok(())
    };
    vault.store.database.write(insert).unwrap();

    let start = monotonic_now().unwrap();
    let (mut after, mut listed, mut more) = (None, Vec::new(), true);
    while more {
        let (entries, goes_on) = vault.list_logins(after, 100).unwrap();
        after = entries.last().map(|entry| *entry.item_id.as_bytes());
        listed.extend(entries);
        more = goes_on;
    }
    let time = monotonic_now().unwrap().saturating_sub(start);
    assert_eq!(listed.len(), 1_000);
    let line = format!("\nlist of 1,000 logins: {time:?}\n");
    io::stdout().lock().write_all(line.as_bytes()).unwrap();
}

/// A process can be killed while a save goes from the log into the file. A page in the file is then half
/// written or missing, and the one in the log is whole. Such a vault is sound, and the open changes
/// neither file.
#[test]
fn a_page_that_is_half_written_or_missing_in_the_file_comes_from_the_log() {
    let place = Place::with_vault("login-log");
    let file = place.vault().join(DATABASE);
    let before = fs::read(&file).unwrap();
    let vault = opened(&place);
    let value = [b'x'; 20_000];
    let payload = LoginPayload {
        name: "made-up name",
        password: Some(BorrowedSecret::new(&value)),
        username: None,
    };
    insert_sealed(&vault, &payload);
    assert!(fs::read(&file).unwrap() == before);
    let in_log = fs::read(log(&place)).unwrap();
    vault.store.close().unwrap();
    let whole = fs::read(&file).unwrap();
    let last = whole.len().saturating_sub(4096);

    fs::write(log(&place), &in_log).unwrap();
    set_mode(&log(&place), 0o600);
    for (case, bytes) in [
        // The third page is the one of the logins.
        ("a page of rows", flipped(&before, 2 * 4096 + 2000)),
        (
            "a page of the value",
            flipped(&whole, last.saturating_add(2000)),
        ),
        (
            "half of the last page",
            whole[..last.saturating_add(2048)].to_vec(),
        ),
        ("no last page", whole[..last].to_vec()),
        ("no page of the value", before),
    ] {
        fs::write(&file, &bytes).unwrap();
        let vault = opened(&place);
        assert!(
            saved(&vault) == [login("made-up name", "", &value)],
            "{case}"
        );
        drop(vault);
        assert!(fs::read(&file).unwrap() == bytes, "{case}");
        assert!(fs::read(log(&place)).unwrap() == in_log, "{case}");
    }

    // The next save moves the log into the file, which then needs it no longer.
    opened(&place)
        .add_login("other name", "", b"made up")
        .unwrap();
    fs::remove_file(log(&place)).unwrap();
    assert_eq!(saved(&opened(&place)).len(), 2);
}

/// Prints how long the open takes with 5,000 logins, and its page check beside the one that SQLCipher
/// makes of the file alone, and sets no limit. An open unseals no login, so
/// random bytes stand in for the values.
#[test]
fn the_time_of_an_open_with_many_logins_is_printed() {
    let place = Place::with_vault("login-many");
    let vault = opened(&place);
    run(
        &vault,
        "WITH RECURSIVE numbers(n) AS
            (SELECT 1 UNION ALL SELECT n + 1 FROM numbers WHERE n < 5000)
        INSERT INTO login SELECT randomblob(16), randomblob(16), randomblob(200) FROM numbers",
    );
    vault.store.close().unwrap();

    let start = monotonic_now().unwrap();
    let vault = opened(&place);
    let time = monotonic_now().unwrap().saturating_sub(start);
    assert_eq!(count(&vault), Ok(5000));
    let length = fs::metadata(place.vault().join(DATABASE)).unwrap().len();
    let line = format!("\nopen with 5,000 logins, {length} bytes: {time:?}\n");
    io::stdout().lock().write_all(line.as_bytes()).unwrap();

    for check in ["PRAGMA quick_check(1)", "PRAGMA cipher_integrity_check"] {
        // Else SQLite takes the pages that the open has read from its memory.
        run(&vault, "PRAGMA shrink_memory");
        let start = monotonic_now().unwrap();
        run(&vault, check);
        let time = monotonic_now().unwrap().saturating_sub(start);
        let line = format!("\n{check}: {time:?}\n");
        io::stdout().lock().write_all(line.as_bytes()).unwrap();
    }
}

#[test]
fn a_failed_commit_is_never_a_saved_login() {
    let place = Place::with_vault("login-commit");
    let mut vault = opened(&place);
    // The link to a row that is not there is checked at the commit.
    run(
        &vault,
        "CREATE TABLE made_up (
            link INTEGER REFERENCES vault (only_row) DEFERRABLE INITIALLY DEFERRED
        );
        CREATE TRIGGER broken AFTER INSERT ON login BEGIN INSERT INTO made_up VALUES (2); END",
    );
    let failed = vault.add_login("made-up name", "", b"made up");
    assert_eq!(failed, Err(StoreError::Storage));
    run(&vault, "DROP TRIGGER broken; DROP TABLE made_up");
    drop(vault);

    let mut vault = opened(&place);
    assert!(saved(&vault).is_empty());
    vault.add_login("made-up name", "", b"made up").unwrap();
}

/// The database may have 40 pages, and the login needs about 50. SQLite gives the error of a full disk
/// when it asks for the next page, but no disk is full here and no write fails. As in the child that
/// saves canaries, a part of the login is in the log by then.
#[test]
fn a_save_without_room_is_an_error_and_saves_nothing() {
    let place = Place::with_vault("login-room");
    let mut vault = opened(&place);
    save_numbered(&mut vault, 0).unwrap();
    run(&vault, "PRAGMA cache_size = 10; PRAGMA max_page_count = 40");
    let (name, username, password) = long_canary();
    let username = username.unwrap();
    let failed = vault.add_login(&name, &username, &password);
    assert_eq!(failed, Err(StoreError::Storage));
    assert!(fs::metadata(log(&place)).unwrap().len() > 20_000);
    assert_no_canary(&place);
    drop(vault);

    // The limit belongs to the connection, so there is room again.
    let mut vault = opened(&place);
    assert!(saved(&vault) == numbered(1));
    vault.add_login(&name, &username, &password).unwrap();
    drop(vault);
    assert_no_canary(&place);
    assert!(saved(&opened(&place)) == [numbered(1), vec![long_canary()]].concat());
}

/// A child that runs this test on the vault of the place. The folder `temp` beside the vault is its
/// folder for temporary files.
fn saving_child(test: &str, place: &Place) -> Command {
    let temp = place.path("temp");
    fs::create_dir_all(&temp).unwrap();
    let mut command = child(test, place);
    command.env("TMPDIR", &temp).env("SQLITE_TMPDIR", &temp);
    command
}

/// The files below a folder that hold one of the three texts.
///
/// # Errors
///
/// The error of the first folder or file that cannot be read. The search is then inconclusive.
fn files_with_a_canary(folder: &Path) -> io::Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        if path.is_dir() {
            found.extend(files_with_a_canary(&path)?);
            continue;
        }
        let bytes = fs::read(&path)?;
        let texts = [NAME.as_bytes(), USERNAME.as_bytes(), PASSWORD];
        if texts.iter().any(|text| holds(&bytes, text)) {
            found.push(path);
        }
    }
    Ok(found)
}

/// No file of the place holds one of the three texts: the database, its log, the index of the log and
/// the folder for temporary files.
#[track_caller]
fn assert_no_canary(place: &Place) {
    match files_with_a_canary(&place.0) {
        Ok(found) => assert!(found.is_empty(), "{found:?}"),
        Err(error) => panic!(
            "inconclusive, {} was not searched: {error}",
            place.0.display()
        ),
    }
}

/// The search of the next two tests sees a text in the clear, and it does not pass over a folder.
#[test]
fn the_search_finds_a_planted_canary_and_reports_a_closed_folder() {
    let place = Place::with_vault("login-search");
    assert_no_canary(&place);
    let planted = place.vault().join("planted");
    for text in [NAME.as_bytes(), USERNAME.as_bytes(), PASSWORD] {
        fs::write(&planted, [&b"before "[..], text, b" after"].concat()).unwrap();
        let found = files_with_a_canary(&place.0).unwrap();
        assert_eq!(found, [planted.as_path()]);
    }
    fs::remove_file(&planted).unwrap();
    set_mode(&place.vault(), 0o000);
    let searched = files_with_a_canary(&place.0);
    set_mode(&place.vault(), 0o700);
    assert!(searched.is_err());
}

/// The login with the three texts, each near the longest field.
fn long_canary() -> Login {
    login(
        &NAME.repeat(3000),
        &USERNAME.repeat(2700),
        &PASSWORD.repeat(2700),
    )
}

/// Saves a login with the three texts at their usual length. The number tells it from the others.
fn save_numbered(vault: &mut OpenVault, number: usize) -> Result<ItemId, StoreError> {
    vault.add_login(&format!("{NAME}{number:04}"), USERNAME, PASSWORD)
}

/// What [`save_numbered`] has saved with the numbers below `count`, sorted.
fn numbered(count: usize) -> Vec<Login> {
    (0..count)
        .map(|number| login(&format!("{NAME}{number:04}"), USERNAME, PASSWORD))
        .collect()
}

/// The work of a child. In a normal run of the tests it does nothing.
///
/// SQLite gets room for 10 pages in memory and the login takes about 50, so the change is larger than
/// its page cache and goes into the log before the commit.
#[test]
fn child_saves_canaries() {
    let Some(folder) = env::var_os(CHILD_FOLDER) else {
        return;
    };
    let mut vault = open_known(Path::new(&folder)).unwrap();
    run(&vault, "PRAGMA cache_size = 10");
    let (name, username, password) = long_canary();
    vault
        .add_login(&name, &username.unwrap(), &password)
        .unwrap();
    // Each of these searches through the ones before it.
    for number in 0..20 {
        save_numbered(&mut vault, number).unwrap();
    }
    // A save empties the log. This leaves all sealed bytes in it.
    run(
        &vault,
        "INSERT INTO login SELECT randomblob(16), version_id, sealed FROM login",
    );
}

/// This is the part of SA/S-25 that the save of a login reaches. ADR 0013, amendment of 2027-01-01 on
/// the first saved logins, names the cells of the row that stay open.
#[test]
fn a_save_that_ends_at_a_step_is_whole_or_absent_and_leaves_no_clear_text() {
    const TEST: &str = "login::tests::child_saves_canaries";
    let log_length = |place: &Place| fs::metadata(log(place)).unwrap().len();

    for (last, expected) in [(1, vec![]), (2, vec![long_canary()])] {
        let place = Place::with_vault("login-step");
        assert!(ends_after(saving_child(TEST, &place), last));
        // Before the commit, the log holds the pages for which there was no room in memory.
        assert_eq!(log_length(&place) > 100_000, last == 1);
        assert_no_canary(&place);
        let vault = opened(&place);
        assert!(saved(&vault) == expected, "{last}");
        assert_no_canary(&place);
    }

    // No step has the number 0, so this child does all its work.
    let place = Place::with_vault("login-all");
    assert!(!ends_after(saving_child(TEST, &place), 0));
    assert!(log_length(&place) > 190_000);
    assert_no_canary(&place);
    let vault = opened(&place);
    assert_eq!(count(&vault), Ok(42));
    vault.store.close().unwrap();
    assert_no_canary(&place);
}

/// The work of a child, which says after each save that it is done, until it is killed or a save fails.
/// In a normal run of the tests it does nothing.
#[test]
fn child_saves_until_it_is_killed() {
    let Some(folder) = env::var_os(CHILD_FOLDER) else {
        return;
    };
    let mut vault = open_known(Path::new(&folder)).unwrap();
    for number in saved(&vault).len()..10_000 {
        let result = save_numbered(&mut vault, number);
        // One write, so that the other side never reads half a number.
        let line = match &result {
            Ok(_) => format!("\nsaved {number}\n"),
            Err(error) => format!("\nnot saved: {error:?}\n"),
        };
        let mut output = io::stdout().lock();
        output.write_all(line.as_bytes()).unwrap();
        output.flush().unwrap();
        if result.is_err() {
            return;
        }
    }
}

/// The system refuses every write of the child past the first 64 or 128 KiB of a file, by the unit of
/// the shell. The database is longer from the start, so a save that adds a page to it still gets into
/// the log and counts, but the log stays. Then the log reaches the limit, and that save fails. SQLite
/// gets another error from a full disk, and no disk is full here.
#[test]
fn a_write_that_the_system_refuses_loses_no_confirmed_login() {
    let place = Place::with_vault("login-refused");
    let length = |path: PathBuf| fs::metadata(path).unwrap().len();
    let (name, username, password) = long_canary();
    opened(&place)
        .add_login(&name, &username.unwrap(), &password)
        .unwrap();
    assert!(length(place.vault().join(DATABASE)) > 128 * 1024);

    let test = "login::tests::child_saves_until_it_is_killed";
    let output = limited_child("trap '' XFSZ; ulimit -f 128 &&", test)
        .env(CHILD_FOLDER, place.vault())
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains("\nnot saved: Storage\n"), "{text}");
    let confirmed = text.lines().filter(|line| line.starts_with("saved "));
    let confirmed = confirmed.count();
    // A log that went into the file would be empty.
    assert!(length(log(&place)) > 60_000);
    assert_no_canary(&place);

    let mut vault = opened(&place);
    let mut found = saved(&vault);
    assert!(found.pop() == Some(long_canary()));
    assert!(
        (confirmed..=confirmed.saturating_add(1)).contains(&found.len()),
        "{} saved, {confirmed} confirmed",
        found.len()
    );
    // The long login has the place of the number 0.
    let next = found.len().saturating_add(1);
    assert!(found == numbered(next)[1..]);
    save_numbered(&mut vault, next).unwrap();
    assert_eq!(length(log(&place)), 0);
}

/// One `kill -9` of a child that does this test, at the time of this many saves after one that it confirmed.
/// Gives back the vault, which is whole, and the last number that the child confirmed.
fn kill_while_saving(test: &str, place: &Place, saves: f64) -> (OpenVault, usize) {
    let mut child = saving_child(test, place)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let mut confirmed = lines.filter_map(|line| {
        let line = line.unwrap();
        line.strip_prefix("saved ")?.parse::<usize>().ok()
    });
    // A save takes longer on one machine than on another, so each kill measures it: the mean of the
    // four saves after the first confirmed one.
    confirmed.next().unwrap();
    let start = monotonic_now().unwrap();
    let known = confirmed.nth(3).unwrap();
    let four_saves = monotonic_now().unwrap().saturating_sub(start);
    thread::sleep(four_saves.mul_f64(saves / 4.0));
    child.kill().unwrap();
    child.wait().unwrap();
    let last = confirmed.last().unwrap_or(known);

    assert_no_canary(place);
    let vault = opened(place);
    let check = vault
        .store
        .database
        .read(|db| db.query_one("PRAGMA integrity_check", (), |row| row.get::<_, String>(0)));
    assert_eq!(check, Ok("ok".to_owned()));
    (vault, last)
}

/// 15 kills for each vault, spread over the time of one save and a little past its end: 1,050 kills on
/// Linux, where one takes the least time, and 15 on a Mac. Each waits for another part of a save, but
/// nobody can say which step it meets. A killed process is no loss of power: what it has written stays
/// with the system. This is one cell of SA/S-23; it also searches the files as the test above does.
#[test]
fn a_kill_at_any_point_loses_no_confirmed_login() {
    // Alone, because SQLCipher locks memory and all tests of one process share its limit.
    let test = "login::tests::a_kill_at_any_point_loses_no_confirmed_login";
    alone(test, || {
        const VAULTS: u32 = if cfg!(target_os = "linux") { 70 } else { 1 };
        for vault in 0..VAULTS {
            // A save opens every saved login, so a new vault keeps it short.
            let place = Place::with_vault("login-kill");
            // The kills of this vault fall between those of the vault before.
            let shift = f64::from(vault) / f64::from(VAULTS);
            for kill in 0_u32..15 {
                let saves = (f64::from(kill) + shift) / 12.0;
                let child = "login::tests::child_saves_until_it_is_killed";
                let (vault, last) = kill_while_saving(child, &place, saves);
                let found = saved(&vault);
                // Every login that was confirmed is there, and at most the one after it, whole. The
                // numbers start at 0.
                let certain = last.saturating_add(1);
                assert!(
                    (certain..=certain.saturating_add(1)).contains(&found.len()),
                    "{} saved, {certain} confirmed, killed after {saves} saves",
                    found.len()
                );
                assert!(found == numbered(found.len()));
            }
        }
    });
}

/// Every row as it is stored: the item id, the version id and the sealed bytes, in the order of the ids.
fn rows(vault: &OpenVault) -> Vec<([u8; 16], [u8; 16], Vec<u8>)> {
    let sql = "SELECT item_id, version_id, sealed FROM login ORDER BY item_id";
    let database = &vault.store.database;
    database
        .read(|db| {
            db.prepare(sql)?
                .query_map((), |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
                .collect()
        })
        .unwrap()
}

/// Changes a password, with room for three usernames.
fn change(
    vault: &mut OpenVault,
    name: &str,
    username: Option<&str>,
    password: &[u8],
) -> Result<Edited, StoreError> {
    vault.change_password(name.as_bytes(), username.map(str::as_bytes), password, 3)
}

/// Deletes a login, with room for three usernames.
fn delete(vault: &mut OpenVault, name: &str, username: Option<&str>) -> Result<Edited, StoreError> {
    vault.delete_login(name.as_bytes(), username.map(str::as_bytes), 3)
}

/// Saves these names and usernames, each with the password `made-up old`, and gives back the vault.
fn filled(place: &Place, logins: &[(&str, &str)]) -> OpenVault {
    let mut vault = opened(place);
    for (name, username) in logins {
        vault.add_login(name, username, b"made-up old").unwrap();
    }
    vault
}

/// The logins that the next two tests change and delete one by one, each as the command names it.
const NAMED: [(&str, &str, Option<&str>); 5] = [
    ("two", "first", Some("first")),
    ("two", "", Some("")),
    ("one", "first", Some("first")),
    ("none", "", None),
    ("none too", "", Some("")),
];

#[test]
fn a_change_replaces_the_password_of_one_login_and_nothing_else() {
    let place = Place::with_vault("login-change");
    let logins = NAMED.map(|(name, username, _)| (name, username));
    drop(filled(&place, &logins));
    let mut expected: Vec<Login> = logins
        .iter()
        .map(|(name, username)| login(name, username, b"made-up old"))
        .collect();
    let longest = [b'x'; 1_024];
    // The same new password twice is a change like any other.
    for password in [
        &b"made up \xFF\0 "[..],
        b"made up \xFF\0 ",
        PASSWORD,
        &longest,
    ] {
        for (index, (name, username, asked)) in NAMED.into_iter().enumerate() {
            let mut vault = opened(&place);
            let before = rows(&vault);
            let changed = change(&mut vault, name, asked, password);
            assert_eq!(changed, Ok(Edited::Done), "{name} {username}");
            vault.store.close().unwrap();

            let vault = opened(&place);
            expected[index] = login(name, username, password);
            let mut sorted = expected.clone();
            sorted.sort();
            assert!(saved(&vault) == sorted, "{name} {username}");
            assert!(search(&vault, name, Some(username)) == one(username, password));
            // One row has another version and other sealed bytes, whose nonce, behind the first byte, is new. The ids and every
            // other row are the same.
            let after = rows(&vault);
            assert_eq!(after.len(), before.len());
            let differ: Vec<_> = before.iter().zip(&after).filter(|(a, b)| a != b).collect();
            let [(old, new)] = differ[..] else {
                panic!("{} rows differ", differ.len());
            };
            assert_eq!(old.0, new.0);
            assert_ne!(old.1, new.1);
            assert_ne!(old.2[1..25], new.2[1..25]);
        }
    }
    assert_no_canary(&place);
}

#[test]
fn a_delete_takes_one_login_and_nothing_else() {
    let place = Place::with_vault("login-delete");
    let mut vault = filled(&place, &NAMED.map(|(name, username, _)| (name, username)));
    vault.add_login(NAME, USERNAME, PASSWORD).unwrap();
    for (name, username, asked) in NAMED.into_iter().chain([(NAME, USERNAME, Some(USERNAME))]) {
        let before = saved(&vault);
        let deleted = delete(&mut vault, name, asked);
        assert_eq!(deleted, Ok(Edited::Done), "{name} {username}");
        vault.store.close().unwrap();
        vault = opened(&place);
        let mut expected = before.clone();
        expected.retain(|(other, user, _)| {
            (other.as_str(), user.as_deref().unwrap_or_default()) != (name, username)
        });
        assert_eq!(expected.len().saturating_add(1), before.len());
        assert!(saved(&vault) == expected, "{name} {username}");
        let (left, _) = vault.list_logins(None, 100).unwrap();
        let left = left.into_iter().filter(|entry| entry.name == name);
        let left: Vec<_> = left.map(|entry| entry.username).collect();
        let gone = if left.is_empty() {
            Edited::NoLogin
        } else {
            Edited::NotInFull(left)
        };
        let again = delete(&mut vault, name, Some(username));
        assert_eq!(again, Ok(gone), "{name} {username}");
    }
    assert!(saved(&vault).is_empty());
    // The name and the username are free again.
    vault.add_login("two", "first", b"made up").unwrap();
    assert_no_canary(&place);
}

/// With a name alone nothing is changed that has a username, not even the only login with that name. With a
/// username that no login of the name has, the answer is the same.
#[test]
fn a_login_that_is_not_named_in_full_is_not_touched() {
    let place = Place::with_vault("login-not-in-full");
    let mut vault = filled(
        &place,
        &[
            ("one", "first"),
            ("two", "first"),
            ("two", ""),
            ("three", "first"),
            ("three", "second"),
            ("three", "third"),
            ("four", "first"),
            ("four", "second"),
            ("four", "third"),
            ("four", ""),
        ],
    );
    let listed = |vault: &OpenVault, name: &str| -> Edited {
        let (entries, _) = vault.list_logins(None, 100).unwrap();
        let entries = entries.into_iter().filter(|entry| entry.name == name);
        Edited::NotInFull(entries.map(|entry| entry.username).collect())
    };
    let before = rows(&vault);
    let cases = [
        ("one", None, listed(&vault, "one")),
        ("two", None, listed(&vault, "two")),
        ("three", None, listed(&vault, "three")),
        // One more than there is room for.
        ("four", None, Edited::NotInFull(vec![])),
        ("four", Some("other"), Edited::NotInFull(vec![])),
        ("one", Some(""), listed(&vault, "one")),
        ("one", Some("First"), listed(&vault, "one")),
        ("one", Some("firs"), listed(&vault, "one")),
        ("three", Some(""), listed(&vault, "three")),
        ("One", Some("first"), Edited::NoLogin),
        ("on", None, Edited::NoLogin),
        ("", None, Edited::NoLogin),
        ("five", None, Edited::NoLogin),
        ("five", Some("first"), Edited::NoLogin),
    ];
    for (name, username, expected) in cases {
        let found = change(&mut vault, name, username, b"made-up new");
        assert_eq!(found.as_ref(), Ok(&expected), "{name} {username:?}");
        let found = delete(&mut vault, name, username);
        assert_eq!(found, Ok(expected), "{name} {username:?}");
        assert!(rows(&vault) == before, "{name} {username:?}");
    }
    for (name, username) in [(&b"one\xFF"[..], None), (b"one", Some(&b"first\xFF"[..]))] {
        let found = vault.change_password(name, username, b"made-up new", 3);
        assert_eq!(found, Ok(Edited::NoLogin));
        let found = vault.delete_login(name, username, 3);
        assert_eq!(found, Ok(Edited::NoLogin));
    }
    assert!(rows(&vault) == before);
    // A login that is named in full is found, however many have the name.
    for username in ["", "third", "first", "second"] {
        let deleted = delete(&mut vault, "four", Some(username));
        assert_eq!(deleted, Ok(Edited::Done), "{username}");
    }
}

/// With room for no username, a name alone still fits a login only when no other one has the name, whichever
/// of the two the search meets first.
#[test]
fn a_name_alone_fits_only_a_single_login_when_there_is_no_room_for_usernames() {
    for (low, random) in [("", "first"), ("first", "")] {
        let place = Place::with_vault("login-edit-no-room");
        let mut vault = opened(&place);
        // The id of this one is low, so nearly every random id comes after it.
        let payload = LoginPayload {
            name: "two",
            password: Some(BorrowedSecret::new(b"made-up old")),
            username: Some(low).filter(|text| !text.is_empty()),
        };
        insert_sealed(&vault, &payload);
        vault.add_login("two", random, b"made-up old").unwrap();
        let before = rows(&vault);
        let changed = vault.change_password(b"two", None, b"made-up new", 0);
        assert_eq!(changed, Ok(Edited::NotInFull(vec![])), "{low:?}");
        let deleted = vault.delete_login(b"two", None, 0);
        assert_eq!(deleted, Ok(Edited::NotInFull(vec![])), "{low:?}");
        assert!(rows(&vault) == before, "{low:?}");

        let deleted = vault.delete_login(b"two", Some(b"first"), 0);
        assert_eq!(deleted, Ok(Edited::Done), "{low:?}");
        // The one without a username is now alone.
        let changed = vault.change_password(b"two", None, b"made-up new", 0);
        assert_eq!(changed, Ok(Edited::Done), "{low:?}");
        assert!(saved(&vault) == [login("two", "", b"made-up new")]);
        let deleted = vault.delete_login(b"two", None, 0);
        assert_eq!(deleted, Ok(Edited::Done), "{low:?}");
        assert!(rows(&vault).is_empty(), "{low:?}");
    }
}

/// A damaged login behind all others shows where the search ends: with a name alone once more logins have the
/// name than there is room for, and with a username only at the login that has it.
#[test]
fn only_a_name_alone_ends_the_search_when_too_many_logins_have_it() {
    let place = Place::with_vault("login-edit-too-many");
    let usernames = ["", "first", "second"];
    let mut vault = filled(&place, &usernames.map(|username| ("three", username)));
    // It does not open under another id, and no random id comes after this one.
    run(
        &vault,
        &format!(
            "INSERT INTO login SELECT x'{}', version_id, sealed FROM login LIMIT 1",
            "FF".repeat(16)
        ),
    );
    let before = rows(&vault);
    for most in 0..5 {
        let alone = if most < usernames.len() {
            Ok(Edited::NotInFull(vec![]))
        } else {
            Err(StoreError::Damaged)
        };
        let other = (Some(&b"other"[..]), Err(StoreError::Damaged));
        for (username, expected) in [(None, alone), other] {
            let changed = vault.change_password(b"three", username, b"made-up new", most);
            assert_eq!(changed, expected, "{most} {username:?}");
            let deleted = vault.delete_login(b"three", username, most);
            assert_eq!(deleted, expected, "{most} {username:?}");
        }
    }
    assert!(rows(&vault) == before);
    // One of the three is the last that the search meets, where there is room for no username.
    for username in usernames.map(|username| Some(username.as_bytes())) {
        let changed = vault.change_password(b"three", username, b"made-up new", 0);
        assert_eq!(changed, Ok(Edited::Done), "{username:?}");
    }
    for username in usernames.map(|username| Some(username.as_bytes())) {
        let deleted = vault.delete_login(b"three", username, 0);
        assert_eq!(deleted, Ok(Edited::Done), "{username:?}");
    }
    assert!(rows(&vault) == before[3..]);
}

/// Each way in which a change or a delete fails leaves every row as it was.
#[test]
fn a_failed_change_or_delete_changes_nothing() {
    let place = Place::with_vault("login-edit-failed");
    let mut vault = filled(&place, &[("made-up name", "first"), ("other", "")]);
    let before = rows(&vault);
    for password in [vec![], vec![b'x'; 65_537]] {
        let failed = change(&mut vault, "other", None, &password);
        assert_eq!(failed, Err(StoreError::Storage));
        assert!(rows(&vault) == before);
    }
    // A link to a row that is not there fails at the commit, and a row that SQLite passes over is no
    // change of one row.
    let link = "INSERT INTO made_up VALUES (2)";
    let pass = "SELECT RAISE(IGNORE)";
    for (when, action, error) in [
        ("AFTER", link, StoreError::Storage),
        ("BEFORE", pass, StoreError::Damaged),
    ] {
        run(
            &vault,
            &format!(
                "CREATE TABLE made_up (
                    link INTEGER REFERENCES vault (only_row) DEFERRABLE INITIALLY DEFERRED
                );
                CREATE TRIGGER one {when} UPDATE ON login BEGIN {action}; END;
                CREATE TRIGGER two {when} DELETE ON login BEGIN {action}; END"
            ),
        );
        let failed = change(&mut vault, "other", None, b"made-up new");
        assert_eq!(failed, Err(error), "{when}");
        let failed = delete(&mut vault, "other", None);
        assert_eq!(failed, Err(error), "{when}");
        assert!(rows(&vault) == before, "{when}");
        run(
            &vault,
            "DROP TRIGGER one; DROP TRIGGER two; DROP TABLE made_up",
        );
    }
    drop(vault);

    // No room for the long password, as in the test of a save.
    let mut vault = opened(&place);
    run(&vault, "PRAGMA cache_size = 10; PRAGMA max_page_count = 10");
    let failed = change(&mut vault, "other", None, &PASSWORD.repeat(2700));
    assert_eq!(failed, Err(StoreError::Storage));
    drop(vault);
    let mut vault = opened(&place);
    assert!(rows(&vault) == before);
    assert_no_canary(&place);
    assert_eq!(delete(&mut vault, "other", None), Ok(Edited::Done));
}

#[test]
fn a_damaged_login_ends_the_change_and_the_delete_that_meet_it() {
    let place = Place::with_vault("login-edit-row");
    let mut vault = filled(&place, &[("made-up name", "first")]);
    // It does not open under another id, and no random id comes before this one.
    run(
        &vault,
        &format!(
            "INSERT INTO login SELECT x'{:032X}', version_id, sealed FROM login",
            1
        ),
    );
    let before = rows(&vault);
    for (name, username) in [("made-up name", Some("first")), ("other", None)] {
        let changed = change(&mut vault, name, username, b"made-up new");
        assert_eq!(changed, Err(StoreError::Damaged));
        let deleted = delete(&mut vault, name, username);
        assert_eq!(deleted, Err(StoreError::Damaged));
    }
    assert!(rows(&vault) == before);
    drop(vault);

    // No random id comes after this one, so a login that is named with its username is found before it.
    let place = Place::with_vault("login-edit-row-behind");
    let mut vault = filled(&place, &[("made-up name", "first")]);
    run(
        &vault,
        &format!(
            "INSERT INTO login SELECT x'{}', version_id, sealed FROM login",
            "FF".repeat(16)
        ),
    );
    let behind = rows(&vault).split_off(1);
    assert_eq!(behind.len(), 1);
    let asked = Some("first");
    let changed = change(&mut vault, "made-up name", asked, b"made-up new");
    assert_eq!(changed, Ok(Edited::Done));
    assert!(rows(&vault).split_off(1) == behind);
    let found = search(&vault, "made-up name", asked);
    assert_eq!(found, one("first", b"made-up new"));
    let deleted = delete(&mut vault, "made-up name", asked);
    assert_eq!(deleted, Ok(Edited::Done));
    assert!(rows(&vault) == behind);
    drop(vault);

    let place = Place::with_vault("login-edit-page");
    let whole = save_long(&place);
    let file = place.vault().join(DATABASE);
    for (case, bytes) in damaged(&whole) {
        for deletes in [false, true] {
            fs::write(&file, &whole).unwrap();
            let mut vault = opened(&place);
            // Both as in the test of a save.
            run(&vault, "PRAGMA shrink_memory");
            fs::write(&file, &bytes).unwrap();
            let asked = Some("made-up username");
            let edited = if deletes {
                delete(&mut vault, "made-up name", asked)
            } else {
                change(&mut vault, "made-up name", asked, b"made-up new")
            };
            assert_eq!(edited, Err(StoreError::Damaged), "{case} {deletes}");
        }
    }
}

/// While another connection reads, the log cannot be emptied. The change counts all the same, and the next
/// save empties the log.
#[test]
fn a_change_counts_when_the_log_cannot_be_emptied() {
    let place = Place::with_vault("login-edit-log");
    let mut vault = filled(&place, &[("one", ""), ("two", "")]);
    let reader = opened(&place);
    run(&reader, "BEGIN; SELECT count(*) FROM login");
    let changed = change(&mut vault, "one", None, b"made-up new");
    assert_eq!(changed, Ok(Edited::Done));
    assert_eq!(delete(&mut vault, "two", None), Ok(Edited::Done));
    assert!(fs::metadata(log(&place)).unwrap().len() > 0);
    run(&reader, "COMMIT");
    drop((reader, vault));

    let mut vault = opened(&place);
    assert!(saved(&vault) == [login("one", "", b"made-up new")]);
    vault.add_login("three", "", b"made up").unwrap();
    assert_eq!(fs::metadata(log(&place)).unwrap().len(), 0);
}

/// The environment variable that tells [`child_edits_once`] to delete.
const DELETES: &str = "KEXAT_TEST_DELETES";

/// The work of a child: one change to a long password, or one delete. In a normal run it does nothing.
#[test]
fn child_edits_once() {
    let Some(folder) = env::var_os(CHILD_FOLDER) else {
        return;
    };
    let mut vault = open_known(Path::new(&folder)).unwrap();
    run(&vault, "PRAGMA cache_size = 10");
    let edited = if env::var_os(DELETES).is_some() {
        delete(&mut vault, "made-up name", None)
    } else {
        change(&mut vault, "made-up name", None, &PASSWORD.repeat(2700))
    };
    assert_eq!(edited, Ok(Edited::Done));
}

#[test]
fn an_edit_that_ends_at_a_step_is_done_or_not_and_leaves_no_clear_text() {
    let other = login("other", "", b"made-up old");
    let old = login("made-up name", "", b"made-up old");
    let new = login("made-up name", "", &PASSWORD.repeat(2700));
    for (deletes, done) in [
        (false, vec![new, other.clone()]),
        (true, vec![other.clone()]),
    ] {
        // The first step is before the commit, the second one after it.
        for (last, expected) in [(1, vec![old.clone(), other.clone()]), (2, done)] {
            let place = Place::with_vault("login-edit-step");
            drop(filled(&place, &[("made-up name", ""), ("other", "")]));
            let mut child = saving_child("login::tests::child_edits_once", &place);
            if deletes {
                child.env(DELETES, "1");
            }
            assert!(ends_after(child, last));
            assert_no_canary(&place);
            assert!(saved(&opened(&place)) == expected, "{deletes} {last}");
        }
    }
}

/// The password of the round with this number.
fn round_password(round: usize) -> Vec<u8> {
    [PASSWORD, format!("{round:04}").as_bytes()].concat()
}

/// The work of a child until it is killed: in each round one change, one delete and one save of the login that
/// it deleted, then the line that the round is done. In a normal run it does nothing.
#[test]
fn child_edits_until_it_is_killed() {
    let Some(folder) = env::var_os(CHILD_FOLDER) else {
        return;
    };
    let mut vault = open_known(Path::new(&folder)).unwrap();
    // After a kill behind the change or the delete, the next child goes on with the next round.
    let (_, _, password) = saved(&vault).swap_remove(0);
    let last = str::from_utf8(password.strip_prefix(PASSWORD).unwrap()).unwrap();
    for round in last.parse::<usize>().unwrap().saturating_add(1)..10_000 {
        let password = round_password(round);
        let changed = change(&mut vault, "changed", None, &password);
        assert_eq!(changed, Ok(Edited::Done));
        let deleted = delete(&mut vault, "deleted", None);
        assert!(matches!(deleted, Ok(Edited::Done | Edited::NoLogin)));
        vault.add_login("deleted", "", &password).unwrap();
        // One write, as in the child that only saves.
        let mut output = io::stdout().lock();
        let line = format!("\nsaved {round}\n");
        output.write_all(line.as_bytes()).unwrap();
        output.flush().unwrap();
    }
}

/// As `a_kill_at_any_point_loses_no_confirmed_login`, for a change and a delete: 15 kills for each vault, spread over the time of
/// one round and a little past its end, 300 on Linux and 15 on a Mac.
#[test]
fn a_kill_at_any_point_leaves_the_old_or_the_new_login() {
    let test = "login::tests::a_kill_at_any_point_leaves_the_old_or_the_new_login";
    alone(test, || {
        const VAULTS: u32 = if cfg!(target_os = "linux") { 20 } else { 1 };
        for vault in 0..VAULTS {
            let place = Place::with_vault("login-edit-kill");
            let mut vault_now = opened(&place);
            for name in ["changed", "deleted"] {
                let password = round_password(0);
                vault_now.add_login(name, "", &password).unwrap();
            }
            drop(vault_now);
            let shift = f64::from(vault) / f64::from(VAULTS);
            for kill in 0_u32..15 {
                let rounds = (f64::from(kill) + shift) / 12.0;
                let child = "login::tests::child_edits_until_it_is_killed";
                let (vault, last) = kill_while_saving(child, &place, rounds);
                let (old, new) = (round_password(last), round_password(last.saturating_add(1)));
                let changed = |password: &[u8]| login("changed", "", password);
                let deleted = |password: &[u8]| login("deleted", "", password);
                // In the order of the work, from the confirmed round to the whole next one.
                let possible = [
                    vec![changed(&old), deleted(&old)],
                    vec![changed(&new), deleted(&old)],
                    vec![changed(&new)],
                    vec![changed(&new), deleted(&new)],
                ];
                assert!(possible.contains(&saved(&vault)), "{last} {rounds}");
            }
        }
    });
}
