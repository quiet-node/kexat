//! Turns a decoded response into the reply of a `send` job: headers removed, secret scrubbed, body
//! cut (ADR 0057, ADR 0020, SA 4.9.3).

use jobframe::{Failure, Response, UpstreamReason};

use crate::request::INJECTED_LINE_CAP;
use crate::response::{Decoded, Header, SEND_BODY_CAP};
use crate::scrub::Scrubber;

/// Bytes that a cut body loses at its end: the longest spelling of the longest header line, six
/// bytes for each byte. A secret that the cut splits lies wholly in these bytes.
pub const DROPPED_TAIL: usize = 6 * INJECTED_LINE_CAP;

/// Cap of all header names together, and of all header values together, after the scrub (ADR 0060).
const HEADER_TOTAL_CAP: usize = 64 * 1024;
/// Cap of the redirect location after the scrub (ADR 0060).
const LOCATION_CAP: usize = 8192;

/// Builds the reply.
///
/// # Errors
///
/// Returns [`UpstreamReason::HeadTooLarge`] when the headers or the redirect location are over their
/// caps after the scrub.
pub fn assemble(decoded: Decoded, scrubber: &Scrubber) -> Result<Response, Failure> {
    let too_large = Failure::Upstream(UpstreamReason::HeadTooLarge);
    let mut scrubbed = false;
    let mut headers: Vec<Header> = Vec::new();
    let (mut name_total, mut value_total) = (0_usize, 0_usize);
    for (name, value) in decoded.headers {
        if is_removed(&name) {
            continue;
        }
        let line = [name.as_slice(), b": ", value.as_slice()].concat();
        let value_start = name.len().saturating_add(2);
        let marks = scrubber.find(&line);
        scrubbed |= marks.any();
        if marks.any_before(value_start) {
            continue;
        }
        let value = marks.replace(&line, value_start, HEADER_TOTAL_CAP);
        name_total = name_total.saturating_add(name.len());
        value_total = value_total.saturating_add(value.len());
        if name_total > HEADER_TOTAL_CAP || value_total > HEADER_TOTAL_CAP {
            return Err(too_large);
        }
        headers.push((name, value));
    }

    let location = headers
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(b"Location"))
        .map(|(_, value)| value.clone())
        .filter(|value| (300..=399).contains(&decoded.status) && !value.is_empty());
    if location
        .as_ref()
        .is_some_and(|value| value.len() > LOCATION_CAP)
    {
        return Err(too_large);
    }

    let marks = scrubber.find(&decoded.body);
    scrubbed |= marks.any();
    let dropped = if decoded.cut { DROPPED_TAIL } else { 0 };
    let kept = decoded.body.len().saturating_sub(dropped);
    let kept = decoded.body.get(..kept).unwrap_or_default();
    let mut body = marks.replace(kept, 0, SEND_BODY_CAP);
    // A marker can be longer than what it replaces, so a scrubbed body can pass the cap again.
    let truncated = decoded.cut || body.len() > SEND_BODY_CAP;
    body.truncate(SEND_BODY_CAP);
    Ok(Response {
        status: decoded.status,
        truncated,
        scrubbed,
        location,
        headers,
        body,
    })
}

/// `Set-Cookie` and `Vault-*` never reach the agent (SA 4.9.3).
fn is_removed(name: &[u8]) -> bool {
    name.eq_ignore_ascii_case(b"Set-Cookie")
        || name
            .get(..6)
            .is_some_and(|start| start.eq_ignore_ascii_case(b"Vault-"))
}
