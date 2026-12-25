//! Compares what was seen with what a case expects.

use crate::cases::{Case, End, Expected};
use crate::driver::Observed;

/// How long after its deadline a process may still be there.
const GRACE_MS: u64 = 1_000;

/// The names of the columns of [`line`], with tabs between them.
pub const COLUMNS: &str = "run\tid\tcriterion\twhat\tbuild\tsystem\tcode\treason\tconnections\t\
                           request\treply\tend_ms\tevents\tresult";

/// The names of the columns of the case that `observed` does not meet.
///
/// # Errors
///
/// Says that the expected request has a broken escape.
pub fn failures(expected: &Expected, observed: &Observed) -> Result<Vec<&'static str>, String> {
    let request = expected.request_bytes(observed.port)?;
    let is_in_time = observed.end_ms.is_some_and(|end_ms| match expected.end {
        End::Any => true,
        End::Within(most) => end_ms <= most,
        End::Deadline => end_ms <= observed.total_ms.saturating_add(GRACE_MS),
    });
    let checks = [
        ("code", expected.answer == observed.answer),
        (
            "connections",
            expected.connections == observed.requests.len(),
        ),
        (
            "request",
            request.is_none_or(|request| observed.requests == [request]),
        ),
        (
            "reply",
            expected.reply.is_none() || expected.reply == observed.reply,
        ),
        ("end_ms", is_in_time),
        (
            "events",
            expected
                .events
                .as_ref()
                .is_none_or(|events| observed.events == format!("start,ready,job,{events}")),
        ),
    ];
    Ok(checks
        .into_iter()
        .filter_map(|(name, is_met)| (!is_met).then_some(name))
        .collect())
}

/// The line of a case in the result table. `labels` are the run, the build and the system.
///
/// A request and a reply can hold the value, so the line only says whether they match.
pub fn line(labels: [&str; 3], case: &Case, observed: &Observed, failures: &[&str]) -> String {
    let [run, build, system] = labels;
    let (code, reason) = observed.answer.map_or_else(
        || ("-".to_owned(), "-".to_owned()),
        |(code, reason)| (code.to_string(), reason.to_string()),
    );
    let compared = |name: &str, is_checked: bool| match (is_checked, failures.contains(&name)) {
        (false, _) => "-",
        (true, false) => "match",
        (true, true) => "differs",
    };
    let result = if failures.is_empty() {
        "pass".to_owned()
    } else {
        format!("fail: {}", failures.join(", "))
    };
    [
        run,
        &case.id,
        &case.criterion,
        &case.what,
        build,
        system,
        &code,
        &reason,
        &observed.requests.len().to_string(),
        compared("request", case.expected.request.is_some()),
        compared("reply", case.expected.reply.is_some()),
        &observed
            .end_ms
            .map_or_else(|| "killed".to_owned(), |ms| ms.to_string()),
        &observed.events,
        &result,
    ]
    .join("\t")
}

#[cfg(test)]
mod tests {
    use super::failures;
    use crate::cases::{End, Expected};
    use crate::driver::Observed;

    fn expected() -> Expected {
        Expected {
            answer: Some((0, 0)),
            connections: 1,
            request: Some("Host: a:@PORT\\r\\n".to_owned()),
            reply: Some("body x\n".to_owned()),
            end: End::Deadline,
            events: Some("exit done".to_owned()),
        }
    }

    fn observed() -> Observed {
        Observed {
            answer: Some((0, 0)),
            reply: Some("body x\n".to_owned()),
            port: 80,
            requests: vec![b"Host: a:80\r\n".to_vec()],
            total_ms: 1_000,
            end_ms: Some(2_000),
            events: "start,ready,job,exit done".to_owned(),
        }
    }

    #[test]
    fn a_case_passes_only_when_everything_matches() {
        assert_eq!(failures(&expected(), &observed()), Ok(vec![]));
        type Change = fn(&mut Observed);
        let changes: [(&str, Change); 8] = [
            ("code", |seen| seen.answer = None),
            ("code", |seen| seen.answer = Some((0, 1))),
            ("request", |seen| seen.requests[0].push(b' ')),
            ("reply", |seen| seen.reply = None),
            ("end_ms", |seen| seen.end_ms = Some(2_001)),
            ("end_ms", |seen| seen.end_ms = None),
            ("events", |seen| seen.events.push_str(",reply")),
            ("events", |seen| seen.events.clear()),
        ];
        for (name, change) in changes {
            let mut seen = observed();
            change(&mut seen);
            assert_eq!(failures(&expected(), &seen), Ok(vec![name]));
        }
    }

    #[test]
    fn a_second_connection_fails_the_case() {
        let mut seen = observed();
        seen.requests.push(Vec::new());
        let names = vec!["connections", "request"];
        assert_eq!(failures(&expected(), &seen), Ok(names));
    }

    #[test]
    fn what_is_not_checked_cannot_fail() {
        let loose = Expected {
            answer: None,
            connections: 0,
            request: None,
            reply: None,
            end: End::Any,
            events: None,
        };
        let seen = Observed {
            answer: None,
            requests: Vec::new(),
            end_ms: Some(u64::MAX),
            ..observed()
        };
        assert_eq!(failures(&loose, &seen), Ok(vec![]));
    }
}
