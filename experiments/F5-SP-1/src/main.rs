//! Throwaway program of spike F5/SP-1. It measures and writes `name=value` lines;
//! `run.sh` judges them. It never prints the key or the text of a failed statement.

use std::collections::HashSet;
use std::ffi::{c_void, CStr};
use std::fmt::Display;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::process::ExitCode;

use rusqlite::{ffi, params, Connection, OpenFlags};

const MARKER: &str = "KEXAT SPIKE THROWAWAY MARKER ROW";
const HEADER: &[u8] = b"SQLite format 3\0";
const PAGE: usize = 4096;
/// About 24 MB of rows, against a default SQLite cache of 2 MB, so a sort must spill.
const ROWS: i64 = 60_000;
/// Prime and coprime with `ROWS`, so `id * STEP % ROWS` visits every value once.
const STEP: i64 = 7_919;

struct Failure {
    step: &'static str,
    code: String,
}

/// An error reduced to a code, because rusqlite errors can carry the SQL text.
trait Code {
    fn code(&self) -> String;
}

impl Code for rusqlite::Error {
    fn code(&self) -> String {
        match self {
            Self::SqliteFailure(error, _) => format!("sqlite:{}", error.extended_code),
            Self::SqlInputError { error, .. } => format!("sqlite:{}", error.extended_code),
            _ => "rusqlite".to_owned(),
        }
    }
}

impl Code for io::Error {
    fn code(&self) -> String {
        format!("io:{:?}", self.raw_os_error())
    }
}

trait At<T> {
    fn at(self, step: &'static str) -> Result<T, Failure>;
}

impl<T, E: Code> At<T> for Result<T, E> {
    fn at(self, step: &'static str) -> Result<T, Failure> {
        self.map_err(|error| Failure {
            step,
            code: error.code(),
        })
    }
}

struct Findings(File);

impl Findings {
    fn put(&mut self, name: &str, value: impl Display) -> Result<(), Failure> {
        writeln!(self.0, "{name}={value}").at("write_findings")
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let [_, mode, data, tmp, out] = args.as_slice() else {
        eprintln!("usage: PROGRAM daemon|once DATA_DIR TMP_DIR FINDINGS_FILE");
        return ExitCode::from(2);
    };
    let Ok(file) = File::create_new(out) else {
        eprintln!("cannot create the findings file, or it exists already");
        return ExitCode::from(2);
    };
    let mut findings = Findings(file);
    let last = match measure(&mut findings, Path::new(data), Path::new(tmp)) {
        Ok(()) => findings.put("done", "yes"),
        Err(failure) => findings.put(&format!("error.{}", failure.step), failure.code),
    };
    if last.is_err() {
        eprintln!("cannot write the findings file");
        return ExitCode::from(2);
    }
    // The daemon stays up so that launchd can show the process that measured.
    if mode == "daemon" {
        loop {
            std::thread::park();
        }
    }
    ExitCode::SUCCESS
}

fn measure(findings: &mut Findings, data: &Path, tmp: &Path) -> Result<(), Failure> {
    // SAFETY: these calls take no argument and cannot fail.
    let (pid, ppid, uid) = unsafe { (libc::getpid(), libc::getppid(), libc::getuid()) };
    findings.put("pid", pid)?;
    findings.put("ppid", ppid)?;
    findings.put("uid", uid)?;
    let tmp_setting = std::env::var("SQLITE_TMPDIR").unwrap_or_default();
    findings.put("sqlite_tmpdir_set", yes(Path::new(&tmp_setting) == tmp))?;

    images(findings)?;
    observers(findings, tmp)?;

    let key = random_key().at("random")?;
    let other_key = random_key().at("random")?;
    let encrypted = data.join("encrypted.db");
    let plain = data.join("plain.db");

    let connection = create(&encrypted, Some(&key)).at("create_encrypted")?;
    fill(&connection, ROWS).at("fill_encrypted")?;
    build_facts(findings, &connection).at("build_facts")??;
    temp_store(findings, &connection, tmp)?;
    connection
        .close()
        .map_err(|(_, error)| error)
        .at("close_encrypted")?;

    let connection = create(&plain, None).at("create_plain")?;
    fill(&connection, ROWS).at("fill_plain")?;
    connection
        .close()
        .map_err(|(_, error)| error)
        .at("close_plain")?;

    bytes(findings, "encrypted", &encrypted)?;
    bytes(findings, "plain", &plain)?;
    findings.put("open.right_key", count_rows(&encrypted, Some(&key)))?;
    findings.put("open.no_key", count_rows(&encrypted, None))?;
    findings.put("open.wrong_key", count_rows(&encrypted, Some(&other_key)))?;
    findings.put("open.plain_no_key", count_rows(&plain, None))
}

fn yes(value: bool) -> &'static str {
    if value {
        "yes"
    } else {
        "no"
    }
}

/// A throwaway raw key in the `x'hex'` form of SQLCipher.
fn random_key() -> io::Result<String> {
    let mut raw = [0_u8; 32];
    File::open("/dev/urandom")?.read_exact(&mut raw)?;
    let hex: String = raw.iter().map(|byte| format!("{byte:02x}")).collect();
    Ok(format!("x'{hex}'"))
}

fn set_key(connection: &Connection, key: Option<&str>) -> rusqlite::Result<()> {
    match key {
        Some(key) => connection.execute_batch(&format!("PRAGMA key = \"{key}\";")),
        None => Ok(()),
    }
}

fn create(path: &Path, key: Option<&str>) -> rusqlite::Result<Connection> {
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_CREATE;
    let connection = Connection::open_with_flags(path, flags)?;
    set_key(&connection, key)?;
    connection.execute_batch(
        "CREATE TABLE spike (id INTEGER PRIMARY KEY, sort_key INTEGER NOT NULL, body TEXT NOT NULL);",
    )?;
    Ok(connection)
}

fn fill(connection: &Connection, rows: i64) -> rusqlite::Result<()> {
    let filler = "plain filler text ".repeat(20);
    connection.execute_batch("BEGIN")?;
    let mut insert = connection.prepare("INSERT INTO spike VALUES (?1, ?2, ?3)")?;
    for id in 0..rows {
        insert.execute(params![
            id,
            id * STEP % rows,
            format!("{MARKER} {id} {filler}")
        ])?;
    }
    connection.execute_batch("COMMIT")
}

/// Reads one text value, or `none` when the pragma returns no row.
fn text(connection: &Connection, sql: &str) -> rusqlite::Result<String> {
    match connection.query_row(sql, [], |row| row.get::<_, String>(0)) {
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok("none".to_owned()),
        other => other,
    }
}

fn build_facts(
    findings: &mut Findings,
    connection: &Connection,
) -> rusqlite::Result<Result<(), Failure>> {
    let mut facts = Vec::new();
    for (name, sql) in [
        ("cipher_version", "PRAGMA cipher_version"),
        ("cipher_provider", "PRAGMA cipher_provider"),
        ("cipher_provider_version", "PRAGMA cipher_provider_version"),
        ("sqlite_version", "SELECT sqlite_version()"),
    ] {
        facts.push((name, text(connection, sql)?));
    }
    let mut statement = connection.prepare("PRAGMA compile_options")?;
    for option in statement.query_map([], |row| row.get::<_, String>(0))? {
        facts.push(("compile_option", option?));
    }
    Ok(facts
        .into_iter()
        .try_for_each(|(name, value)| findings.put(name, value)))
}

/// Which loaded image provides the SQLite functions that rusqlite calls.
fn images(findings: &mut Findings) -> Result<(), Failure> {
    let own = image_of(main as *const () as *const c_void);
    findings.put("image.own", &own.1)?;
    for (name, address) in [
        (
            "sqlite3_open_v2",
            ffi::sqlite3_open_v2 as *const () as *const c_void,
        ),
        (
            "sqlite3_prepare_v2",
            ffi::sqlite3_prepare_v2 as *const () as *const c_void,
        ),
        (
            "sqlite3_step",
            ffi::sqlite3_step as *const () as *const c_void,
        ),
        // Positive control: must come from another image.
        ("control_write", libc::write as *const () as *const c_void),
    ] {
        let image = image_of(address);
        let same = own.0 != 0 && image.0 == own.0;
        findings.put(&format!("image.{name}.own"), yes(same))?;
        findings.put(&format!("image.{name}"), image.1)?;
    }
    // Recorded only: a system framework may load the system library for itself.
    // SAFETY: the index stays below the count; a null name is skipped.
    for index in 0..unsafe { libc::_dyld_image_count() } {
        let name = unsafe { libc::_dyld_get_image_name(index) };
        if !name.is_null() {
            let name = unsafe { CStr::from_ptr(name) }.to_string_lossy();
            if name.contains("sqlite") {
                findings.put("loaded_image", name)?;
            }
        }
    }
    Ok(())
}

/// The base address and path of the image that holds `address`; base 0 if unknown.
fn image_of(address: *const c_void) -> (usize, String) {
    // SAFETY: all-zero is a valid Dl_info, and dladdr only writes into it.
    let mut info: libc::Dl_info = unsafe { std::mem::zeroed() };
    let found = unsafe { libc::dladdr(address, &mut info) };
    if found == 0 || info.dli_fname.is_null() {
        return (0, "unknown".to_owned());
    }
    // SAFETY: dladdr returned a non-null C string owned by the loader.
    let name = unsafe { CStr::from_ptr(info.dli_fname) };
    (info.dli_fbase as usize, name.to_string_lossy().into_owned())
}

/// The regular files this process holds open, by device and inode.
fn open_files() -> HashSet<(i32, u64)> {
    let mut files = HashSet::new();
    for descriptor in 0..4096 {
        // SAFETY: fstat fails on a closed descriptor and otherwise fills `stat`.
        let mut stat: libc::stat = unsafe { std::mem::zeroed() };
        if unsafe { libc::fstat(descriptor, &mut stat) } == 0
            && stat.st_mode & libc::S_IFMT == libc::S_IFREG
        {
            files.insert((stat.st_dev, stat.st_ino));
        }
    }
    files
}

/// Changes when any entry is added to or removed from the directory.
fn stamp(directory: &Path) -> Result<(i64, i64), Failure> {
    let metadata = fs::metadata(directory).at("stat_tmp")?;
    Ok((metadata.mtime(), metadata.mtime_nsec()))
}

/// SQLite unlinks a temporary file right after opening it, so a listing cannot
/// show one. This does the same and records whether both observers notice.
fn observers(findings: &mut Findings, tmp: &Path) -> Result<(), Failure> {
    let (files, before) = (open_files(), stamp(tmp)?);
    let path = tmp.join("observer-self-test");
    let held = File::create_new(&path).at("self_test")?;
    fs::remove_file(&path).at("self_test")?;
    let seen = open_files().difference(&files).count();
    drop(held);
    findings.put("observer.open_file_seen", yes(seen == 1))?;
    findings.put("observer.tmp_change_seen", yes(stamp(tmp)? != before))
}

/// Asks for file storage, then runs two workloads that need temporary space.
fn temp_store(findings: &mut Findings, connection: &Connection, tmp: &Path) -> Result<(), Failure> {
    connection
        .execute_batch("PRAGMA temp_store = FILE;")
        .at("temp_store")?;
    let readback: i64 = connection
        .query_row("PRAGMA temp_store", [], |row| row.get(0))
        .at("temp_store")?;
    findings.put("temp_store_readback", readback)?;

    let (files, before) = (open_files(), stamp(tmp)?);
    let mut opened = 0;
    let mut rows_seen = 0;
    let mut ordered = true;
    {
        let mut statement = connection
            .prepare("SELECT sort_key, body FROM spike ORDER BY sort_key")
            .at("sort")?;
        let mut rows = statement.query([]).at("sort")?;
        while let Some(row) = rows.next().at("sort")? {
            if rows_seen == 0 {
                // The whole input is sorted before the first row is returned.
                opened = open_files().difference(&files).count();
            }
            ordered &= row.get::<_, i64>(0).at("sort")? == rows_seen;
            rows_seen += 1;
        }
    }
    findings.put("sort.complete", yes(ordered && rows_seen == ROWS))?;
    findings.put("sort.files_opened", opened)?;
    findings.put("sort.tmp_changed", yes(stamp(tmp)? != before))?;

    let (files, before) = (open_files(), stamp(tmp)?);
    connection
        .execute_batch("CREATE TEMP TABLE copy AS SELECT * FROM spike;")
        .at("temp_table")?;
    let copied: i64 = connection
        .query_row("SELECT count(*) FROM temp.copy", [], |row| row.get(0))
        .at("temp_table")?;
    let opened = open_files().difference(&files).count();
    findings.put("table.complete", yes(copied == ROWS))?;
    findings.put("table.files_opened", opened)?;
    findings.put("table.tmp_changed", yes(stamp(tmp)? != before))
}

/// Header text, marker count and byte statistics of a closed database file.
fn bytes(findings: &mut Findings, name: &str, path: &Path) -> Result<(), Failure> {
    let content = fs::read(path).at("read_database")?;
    let count = |needle: &[u8]| {
        content
            .windows(needle.len())
            .filter(|window| *window == needle)
            .count()
    };
    let worst_page = content
        .chunks_exact(PAGE)
        .map(chi_square)
        .fold(0.0, f64::max);
    findings.put(&format!("{name}.size"), content.len())?;
    findings.put(&format!("{name}.header_texts"), count(HEADER))?;
    findings.put(&format!("{name}.markers"), count(MARKER.as_bytes()))?;
    findings.put(
        &format!("{name}.chi_square"),
        format!("{:.0}", chi_square(&content)),
    )?;
    findings.put(&format!("{name}.worst_page"), format!("{worst_page:.0}"))
}

/// Chi-square of the byte counts against equal counts, 255 degrees of freedom:
/// about 255 with a standard deviation of about 23 for random bytes.
fn chi_square(content: &[u8]) -> f64 {
    let mut counts = [0_u32; 256];
    for byte in content {
        counts[usize::from(*byte)] += 1;
    }
    let expected = content.len() as f64 / 256.0;
    counts
        .iter()
        .map(|count| (f64::from(*count) - expected).powi(2) / expected)
        .sum()
}

/// `rows:N` when the table can be read, otherwise the error code.
fn count_rows(path: &Path, key: Option<&str>) -> String {
    let read = || -> rusqlite::Result<i64> {
        let connection = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        set_key(&connection, key)?;
        connection.query_row("SELECT count(*) FROM spike", [], |row| row.get(0))
    };
    match read() {
        Ok(rows) => format!("rows:{rows}"),
        Err(error) => error.code(),
    }
}
