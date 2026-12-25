//! The cases: a job, a server, the behaviour of the core, and what must be seen.
//!
//! A set is a folder with the table `cases.tsv` and the files that it names. The table has tabs
//! between its columns and their names in its first line. A line that starts with `#` is a note.
//!
//! - `id`: the set and three digits. A number is never used again.
//! - `criterion`: the pass criterion of the row that the case belongs to, or `-` for a rule that no
//!   criterion of the row names.
//! - `what`: the case in a few words.
//! - `job`: a file in the form of the `job-file` crate, where `@PORT` stands for the port of the
//!   server in hex.
//! - `server`: a step file, or `-` for a port on which nothing listens.
//! - `core`: `read`, `close <ms>`, `extra <ms>` or `deaf`, see [`Core`].
//! - `code` and `reason`: the numbers of the reply (ADR 0060), or `-` when no reply may come.
//! - `connections`: how many connections the server must see.
//! - `request`: a file with the exact bytes of the request in the form of [`crate::text`], or `-`.
//! - `reply`: a file with the reply in the form of [`crate::render`], or `-`.
//! - `end_ms`: the most milliseconds from the job to the end of the process. `deadline` stands for
//!   the total time of the job and one second more, and `any` for no check.
//! - `events`: the events after `start`, `ready` and `job`, with commas between them, or `any`.
//!
//! In the files of a server and a request `@VALUE` stands for the value of the case, and in those
//! of a request `@PORT` for the port of the server.

use std::fs;
use std::path::Path;
use std::time::Duration;

use echo_forms::throwaway;

use crate::generated;
use crate::steps::{self, Step};
use crate::text::unescape;

const COLUMNS: &str = "id\tcriterion\twhat\tjob\tserver\tcore\tcode\treason\tconnections\trequest\t\
                       reply\tend_ms\tevents";
/// The sets that have a folder.
const FILE_SETS: [&str; 5] = ["writer", "decode", "stall", "address", "path"];
/// Length of the value of a case from a file.
const VALUE_LEN: usize = 40;

/// One case.
pub struct Case {
    /// The set and three digits.
    pub id: String,
    /// The pass criterion that the case belongs to, or `-`.
    pub criterion: String,
    /// The case in a few words.
    pub what: String,
    /// The job in the form of the `job-file` crate, with `@PORT` for the port.
    pub job: String,
    /// A generated throwaway value.
    pub value: Vec<u8>,
    /// The steps of the server, or `None` for a port on which nothing listens.
    pub server: Option<Vec<Step>>,
    /// What the core does after it has sent the job.
    pub core: Core,
    /// What must be seen.
    pub expected: Expected,
}

/// What the core does after it has sent the job.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Core {
    /// It reads the reply.
    Read,
    /// It waits and closes the job connection.
    Close(Duration),
    /// It waits and sends one byte more, which no core does.
    Extra(Duration),
    /// It keeps the connection open and never reads.
    Deaf,
}

/// What must be seen.
pub struct Expected {
    /// The code and the reason of the reply, or `None` when no reply may come. The reason is 0 for
    /// a code without one.
    pub answer: Option<(u16, u16)>,
    /// How many connections the server sees.
    pub connections: usize,
    /// The exact request, with `@PORT` for the port, or `None` for no check.
    pub request: Option<String>,
    /// The exact reply in the form of [`crate::render`], or `None` for no check.
    pub reply: Option<String>,
    /// When the process ends.
    pub end: End,
    /// The events after `start`, `ready` and `job`, or `None` for no check.
    pub events: Option<String>,
}

/// When the process must have ended.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum End {
    /// There is no check beyond the limit of the driver.
    Any,
    /// At most this long after the job.
    Within(u64),
    /// At most one second after the total deadline of the job.
    Deadline,
}

/// All cases: those of the sets under `root` and the generated ones.
///
/// # Errors
///
/// Says which file or line is at fault.
pub fn all(root: &Path) -> Result<Vec<Case>, String> {
    let mut cases = Vec::new();
    for set in FILE_SETS {
        cases.extend(load(&root.join(set))?);
    }
    cases.extend(generated::writer());
    cases.extend(generated::scrub());
    Ok(cases)
}

/// Reads the set in `folder`. Each case gets a fresh value.
///
/// # Errors
///
/// Says which file or line is at fault.
fn load(folder: &Path) -> Result<Vec<Case>, String> {
    let table = read_file(folder, "cases.tsv")?;
    let mut lines = table.lines().filter(|line| !line.starts_with('#'));
    if lines.next() != Some(COLUMNS) {
        return Err(format!("{}: wrong column names", folder.display()));
    }
    lines
        .map(|line| case(folder, line).map_err(|fault| format!("{line}: {fault}")))
        .collect()
}

fn read_file(folder: &Path, name: &str) -> Result<String, String> {
    let path = folder.join(name);
    fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))
}

fn case(folder: &Path, line: &str) -> Result<Case, String> {
    let columns: Vec<&str> = line.split('\t').collect();
    let &[
        id,
        criterion,
        what,
        job,
        server,
        core,
        code,
        reason,
        connections,
        request,
        reply,
        end_ms,
        events,
    ] = columns.as_slice()
    else {
        return Err("wrong number of columns".to_owned());
    };
    let value = throwaway(VALUE_LEN);
    let value_text = String::from_utf8_lossy(&value);
    let file = |name: &str| read_file(folder, name);
    Ok(Case {
        id: id.to_owned(),
        criterion: criterion.to_owned(),
        what: what.to_owned(),
        job: file(job)?,
        server: given(server)
            .map(|name| {
                steps::read(&file(name)?.replace("@VALUE", &value_text))
                    .map_err(|line| format!("{name}: line {line} is no step"))
            })
            .transpose()?,
        core: core_mode(core).ok_or("wrong core")?,
        expected: Expected {
            answer: given(code)
                .map(|code| Ok::<_, String>((number(code)?, number(reason)?)))
                .transpose()?,
            connections: number(connections)?,
            request: given(request)
                .map(|name| Ok::<_, String>(file(name)?.replace("@VALUE", &value_text)))
                .transpose()?,
            reply: given(reply).map(file).transpose()?,
            end: match end_ms {
                "any" => End::Any,
                "deadline" => End::Deadline,
                ms => End::Within(number(ms)?),
            },
            events: (events != "any").then(|| events.to_owned()),
        },
        value,
    })
}

fn given(column: &str) -> Option<&str> {
    (column != "-").then_some(column)
}

fn number<T: std::str::FromStr>(column: &str) -> Result<T, String> {
    column.parse().map_err(|_| format!("no number: {column}"))
}

fn core_mode(column: &str) -> Option<Core> {
    let time = |ms: &str| ms.parse().ok().map(Duration::from_millis);
    match column.split_once(' ') {
        None if column == "read" => Some(Core::Read),
        None if column == "deaf" => Some(Core::Deaf),
        Some(("close", ms)) => time(ms).map(Core::Close),
        Some(("extra", ms)) => time(ms).map(Core::Extra),
        _ => None,
    }
}

impl Expected {
    /// The bytes of the request for a server on `port`, or `None` for no check.
    ///
    /// # Errors
    ///
    /// Says that the text has a broken escape.
    pub fn request_bytes(&self, port: u16) -> Result<Option<Vec<u8>>, String> {
        self.request
            .as_ref()
            .map(|text| {
                unescape(&text.replace("@PORT", &port.to_string()))
                    .ok_or_else(|| "a broken escape in the request".to_owned())
            })
            .transpose()
    }
}
