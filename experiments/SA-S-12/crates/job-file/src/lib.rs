//! The job files of the test cases: one field per line, its tag of ADR 0060 in four hex digits, one
//! space, then its bytes in hex. Lines that start with `#` are notes.
//!
//! `0019 @VALUE` stands for the secret value, so no file holds one. A file with that line is a
//! `send` job, and any other file is an update check.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

use std::io;

use jobframe::{Job, Limits, SendJob, UpdateJob};
use spike_sys::SecretBuffer;

/// Why a file gives no job.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum JobFileError {
    /// The line with this number, counted from 1, is not a tag and its bytes, or repeats a tag.
    Line(usize),
    /// The field with this tag is missing, or its number has the wrong size.
    Field(u16),
    /// This tag does not belong to the job.
    Unknown(u16),
    /// The secret value could not be had.
    Value(io::ErrorKind),
}

/// The fields of one file, still without the secret value.
pub struct JobFile {
    fields: Fields,
    total_ms: u32,
}

impl JobFile {
    /// Reads the lines of a file.
    ///
    /// # Errors
    ///
    /// Returns the first faulty line, or [`JobFileError::Field`] when the total time is missing.
    pub fn read(text: &str) -> Result<Self, JobFileError> {
        let mut fields = Fields::read(text)?;
        let total_ms = u32::from_be_bytes(fields.number(0x001b)?);
        Ok(Self { fields, total_ms })
    }

    /// The total time of the job in the file, in milliseconds.
    pub fn total_ms(&self) -> u32 {
        self.total_ms
    }

    /// Whether the job is a `send` job, which carries the secret value.
    pub fn is_send(&self) -> bool {
        self.fields.has_secret
    }

    /// Makes the job with `total_ms` left. `value` is called for a `send` job only.
    ///
    /// The limits of the single fields are not checked here: `jobframe` refuses to write a job
    /// that breaks one.
    ///
    /// # Errors
    ///
    /// Returns the first missing, wrong or foreign field, or the error of `value`.
    pub fn into_job(
        self,
        total_ms: u32,
        value: impl FnOnce() -> io::Result<SecretBuffer>,
    ) -> Result<Job, JobFileError> {
        let mut fields = self.fields;
        let limits = Limits {
            total_ms,
            idle_ms: u32::from_be_bytes(fields.number(0x001c)?),
        };
        let job = if fields.has_secret {
            Job::Send(SendJob {
                recorded_host: fields.bytes(0x0010)?,
                request_host: fields.bytes(0x0011)?,
                port: u16::from_be_bytes(fields.number(0x0012)?),
                recorded_private: fields.number(0x0013)? != [0],
                method: fields.bytes(0x0014)?,
                path: fields.bytes(0x0015)?,
                headers: fields.bytes(0x0016)?,
                injected_name: fields.bytes(0x0017)?,
                injected_prefix: fields.bytes(0x0018)?,
                body: fields.take(0x001a),
                limits,
                secret: value().map_err(|error| JobFileError::Value(error.kind()))?,
            })
        } else {
            Job::UpdateCheck(UpdateJob {
                host: fields.bytes(0x0011)?,
                port: u16::from_be_bytes(fields.number(0x0012)?),
                path: fields.bytes(0x0015)?,
                limits,
            })
        };
        match fields.found.first() {
            Some((tag, _)) => Err(JobFileError::Unknown(*tag)),
            None => Ok(job),
        }
    }
}

struct Fields {
    found: Vec<(u16, Vec<u8>)>,
    has_secret: bool,
}

impl Fields {
    fn read(text: &str) -> Result<Self, JobFileError> {
        let mut fields = Self {
            found: Vec::new(),
            has_secret: false,
        };
        for (line, number) in text.lines().zip(1..) {
            let fault = JobFileError::Line(number);
            if line.starts_with('#') {
                continue;
            }
            if line == "0019 @VALUE" && !fields.has_secret {
                fields.has_secret = true;
                continue;
            }
            let (tag, bytes) = line.split_once(' ').ok_or(fault)?;
            let tag = hex(tag)
                .and_then(|tag| tag.try_into().ok())
                .map(u16::from_be_bytes)
                .ok_or(fault)?;
            if fields.found.iter().any(|(other, _)| *other == tag) {
                return Err(fault);
            }
            fields.found.push((tag, hex(bytes).ok_or(fault)?));
        }
        Ok(fields)
    }

    fn take(&mut self, tag: u16) -> Option<Vec<u8>> {
        let place = self.found.iter().position(|(other, _)| *other == tag)?;
        Some(self.found.remove(place).1)
    }

    fn bytes(&mut self, tag: u16) -> Result<Vec<u8>, JobFileError> {
        self.take(tag).ok_or(JobFileError::Field(tag))
    }

    fn number<const N: usize>(&mut self, tag: u16) -> Result<[u8; N], JobFileError> {
        self.bytes(tag)?
            .try_into()
            .map_err(|_| JobFileError::Field(tag))
    }
}

fn hex(text: &str) -> Option<Vec<u8>> {
    let digits: Vec<u8> = text
        .chars()
        .map(|digit| digit.to_digit(16).and_then(|digit| digit.try_into().ok()))
        .collect::<Option<_>>()?;
    let (pairs, rest) = digits.as_chunks::<2>();
    rest.is_empty()
        .then(|| pairs.iter().map(|[high, low]| high << 4 | low).collect())
}

#[cfg(test)]
mod tests {
    use std::io;

    use jobframe::{Job, Limits};
    use spike_sys::SecretBuffer;

    use super::{JobFile, JobFileError};

    const UPDATE: &str =
        "# A note\n0011 612e74657374\n0012 01bb\n0015 2F\n001b 0000d6d8\n001c 000003e8\n";
    const SEND: &str =
        "0010 612e74657374\n0013 00\n0014 474554\n0016 \n0017 58\n0018 \n0019 @VALUE\n";

    fn job(
        text: &str,
        value: impl FnOnce() -> io::Result<SecretBuffer>,
    ) -> Result<Job, JobFileError> {
        JobFile::read(text)?.into_job(54_321, value)
    }

    fn error(text: &str) -> Option<JobFileError> {
        job(text, || SecretBuffer::new(1)).err()
    }

    #[test]
    fn a_file_with_the_value_line_is_a_send_job() {
        let Ok(Job::Send(job)) = job(&format!("{SEND}{UPDATE}"), || SecretBuffer::new(7)) else {
            panic!("no send job");
        };
        assert_eq!(job.recorded_host, b"a.test");
        assert_eq!((job.port, job.recorded_private), (443, false));
        assert_eq!((job.method, job.path), (b"GET".to_vec(), b"/".to_vec()));
        assert!(job.headers.is_empty() && job.injected_prefix.is_empty());
        assert_eq!(job.secret.bytes().len(), 7);
        assert_eq!(job.body, None);
        let limits = Limits {
            total_ms: 54_321,
            idle_ms: 1_000,
        };
        assert_eq!(job.limits, limits);
    }

    #[test]
    fn a_file_tells_its_total_time_and_kind_before_the_job_is_made() {
        for (text, is_send) in [
            (UPDATE.to_owned(), false),
            (format!("{SEND}{UPDATE}"), true),
        ] {
            let Ok(file) = JobFile::read(&text) else {
                panic!("not read: {text:?}");
            };
            assert_eq!((file.total_ms(), file.is_send()), (55_000, is_send));
        }
    }

    #[test]
    fn an_update_check_asks_for_no_value() {
        let made = job(UPDATE, || panic!("the value was asked for"));
        assert!(matches!(made, Ok(Job::UpdateCheck(job)) if job.host == b"a.test"));
    }

    #[test]
    fn a_faulty_file_gives_no_job() {
        for (text, fault) in [
            (String::new(), JobFileError::Field(0x001b)),
            (format!("{UPDATE}\n"), JobFileError::Line(7)),
            (format!("{UPDATE}0012 01bb\n"), JobFileError::Line(7)),
            (format!("{UPDATE}12 01\n"), JobFileError::Line(7)),
            (format!("{UPDATE}001a 012\n"), JobFileError::Line(7)),
            (format!("{UPDATE}001a 0g\n"), JobFileError::Line(7)),
            (format!("{UPDATE}0019 @OTHER\n"), JobFileError::Line(7)),
            (format!("{UPDATE}001a 00\n"), JobFileError::Unknown(0x001a)),
            (UPDATE.replace("01bb", "bb"), JobFileError::Field(0x0012)),
            (format!("{SEND}{SEND}"), JobFileError::Line(8)),
        ] {
            assert_eq!(error(&text), Some(fault), "{text:?}");
        }
        let failed = job(&format!("{SEND}{UPDATE}"), || {
            Err(io::ErrorKind::NotFound.into())
        });
        assert_eq!(
            failed.err(),
            Some(JobFileError::Value(io::ErrorKind::NotFound))
        );
    }
}
