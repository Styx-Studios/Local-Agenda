//! The one place the window touches the network for calendars: downloading the `.ics` of a
//! subscription the user created. HTTPS only (redirects too), through the client and the pure-Rust
//! TLS the updater already ships (`ureq` + `rustls-rustcrypto`, the system's certificate check,
//! the system proxy); a time limit, few redirects and the 8 MiB cap. No cookies, no credentials,
//! nothing about the person in the request.

use std::io::Read;
use std::time::Duration;

use localagenda_core::subscribe::{MAX_ICS_BYTES, subscription_url};

/// How many redirects a link may take before it is refused.
const MAX_REDIRECTS: u32 = 5;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
/// The whole request, from connecting to the last byte.
const TOTAL_TIMEOUT: Duration = Duration::from_secs(60);

/// Download the `.ics` at `url` (normalized again here: `http://` never leaves the app).
pub fn fetch(url: &str) -> Result<String, String> {
    let url = subscription_url(url).map_err(|e| e.to_string())?;
    let tls = ureq::tls::TlsConfig::builder()
        .root_certs(ureq::tls::RootCerts::PlatformVerifier)
        .unversioned_rustls_crypto_provider(craft_update::tls::pure_provider())
        .build();
    let agent = ureq::Agent::config_builder()
        .tls_config(tls)
        .proxy(craft_update::proxy::pick())
        .https_only(true)
        .max_redirects(MAX_REDIRECTS)
        .timeout_connect(Some(CONNECT_TIMEOUT))
        .timeout_global(Some(TOTAL_TIMEOUT))
        .http_status_as_error(false)
        .user_agent(concat!("LocalAgenda/", env!("CARGO_PKG_VERSION")))
        .build()
        .new_agent();
    let host = host_of(&url);
    let mut resp = agent.get(&url).header("Accept", "text/calendar, */*;q=0.5").call().map_err(|e| format!("could not reach {host} ({e})"))?;
    let status = resp.status().as_u16();
    if status != 200 {
        return Err(format!("{host} answered HTTP {status}"));
    }
    let announced = resp.headers().get("content-length").and_then(|v| v.to_str().ok()).and_then(|v| v.trim().parse::<u64>().ok());
    if announced.is_some_and(|n| n > MAX_ICS_BYTES as u64) {
        return Err(too_big(host));
    }
    read_capped(resp.body_mut().with_config().reader(), MAX_ICS_BYTES).map_err(|e| if e == TOO_BIG { too_big(host) } else { e })
}

const TOO_BIG: &str = "too big";

fn too_big(host: &str) -> String {
    format!("{host} sent a calendar larger than {} MiB", MAX_ICS_BYTES / (1024 * 1024))
}

/// Read at most `max` bytes of text: one byte more means the answer is refused whole (never cut
/// into something that only half parses). The cap applies to the decoded body, after gzip.
pub fn read_capped(reader: impl Read, max: usize) -> Result<String, String> {
    let mut bytes = Vec::new();
    reader.take((max as u64).saturating_add(1)).read_to_end(&mut bytes).map_err(|e| format!("the download stopped ({e})"))?;
    if bytes.len() > max {
        return Err(TOO_BIG.to_string());
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// The host of an `https://` link, for messages.
fn host_of(url: &str) -> &str {
    url.split_once("://").and_then(|(_, rest)| rest.split(['/', '?', '#']).next()).unwrap_or(url)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_body_over_the_cap_is_refused_whole() {
        assert_eq!(read_capped(&b"BEGIN:VCALENDAR"[..], 64).as_deref(), Ok("BEGIN:VCALENDAR"));
        assert_eq!(read_capped(&[b'x'; 65][..], 64), Err(TOO_BIG.to_string()));
        assert_eq!(read_capped(&[b'x'; 64][..], 64).map(|s| s.len()), Ok(64));
    }

    #[test]
    fn plain_http_never_leaves_the_app() {
        // Refused before any connection is made (no network in tests).
        let err = fetch("http://example.org/a.ics").unwrap_err();
        assert!(err.contains("https://"), "{err}");
        assert!(fetch("file:///etc/passwd").is_err());
    }

    #[test]
    fn the_host_names_the_server_in_messages() {
        assert_eq!(host_of("https://example.org:8443/a.ics?x"), "example.org:8443");
    }
}
