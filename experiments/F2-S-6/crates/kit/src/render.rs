//! A reply of the courier as text, so that a case can state the whole reply it expects.

use jobframe::{Response, SendReply, UpdateReply};

use crate::text::escape;

/// The text of a reply to a `send` job, or `None` for a failure, which has only a code.
///
/// The lines are `status <number>`, `truncated` and `scrubbed` if set, `location <text>` if there
/// is one, `header <name>: <value>` for each header, and `body <text>`.
pub fn send_reply(reply: &SendReply) -> Option<String> {
    reply.as_ref().ok().map(response)
}

/// The text of a reply to an update check: `body <text>`, or `None` for a failure.
pub fn update_reply(reply: &UpdateReply) -> Option<String> {
    reply.as_ref().ok().map(|body| body_line(body))
}

/// The text of `response`, as [`send_reply`] spells it.
pub fn response(response: &Response) -> String {
    let mut text = format!("status {}\n", response.status);
    if response.truncated {
        text.push_str("truncated\n");
    }
    if response.scrubbed {
        text.push_str("scrubbed\n");
    }
    if let Some(location) = &response.location {
        text.push_str(&format!("location {}\n", escape(location)));
    }
    for (name, value) in &response.headers {
        text.push_str(&format!("header {}: {}\n", escape(name), escape(value)));
    }
    text + &body_line(&response.body)
}

fn body_line(body: &[u8]) -> String {
    format!("body {}\n", escape(body))
}

#[cfg(test)]
mod tests {
    use jobframe::Response;

    use super::{send_reply, update_reply};

    #[test]
    fn a_reply_is_spelled_line_by_line() {
        let response = Response {
            status: 302,
            truncated: true,
            scrubbed: true,
            location: Some(b"/next".to_vec()),
            headers: vec![(b"X-A".to_vec(), b"1".to_vec())],
            body: b"a\n".to_vec(),
        };
        let text = "status 302\ntruncated\nscrubbed\nlocation /next\nheader X-A: 1\nbody a\\n\n";
        assert_eq!(send_reply(&Ok(response)).as_deref(), Some(text));
        assert_eq!(update_reply(&Ok(Vec::new())).as_deref(), Some("body \n"));
    }
}
