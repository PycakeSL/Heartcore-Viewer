// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/fslslbridge.cpp, newview/fslslbridge.h
//     Copyright (C) 2011-2017, The Phoenix Firestorm Project, Inc.
//     originally LGPL 2.1 only
//     with changes by Tozh Taurog (FS:TT, viewer-to-bridge requests) and
//     Ansariel Hiller (their current form)
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! Private HTTPS commands to Heartcore's worn LSL bridge. As FSLSLBridge's
//! viewerToLSL, the request runs off the frame thread; endpoint credentials
//! never enter a log, cache or saved preference.
use std::{fmt, sync::OnceLock, time::Duration};
use uuid::Uuid;

pub mod query;

#[derive(Clone)]
pub struct Endpoint {
    pub url: String,
    pub token: Uuid,
}

impl fmt::Debug for Endpoint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Endpoint(<private>)")
    }
}

/// Only Second Life simulator HTTP-in URLs are accepted. In particular a
/// chat message cannot turn this client into a general HTTP requester.
pub fn valid_url(value: &str) -> bool {
    let Ok(url) = reqwest::Url::parse(value) else { return false };
    url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.query().is_none()
        && url.fragment().is_none()
        && url
            .host_str()
            .is_some_and(|host| host.ends_with(".lindenlab.com") || host.ends_with(".secondlife.com") || host.ends_with(".secondlife.io"))
        && url
            .path()
            .strip_prefix("/cap/")
            .is_some_and(|key| Uuid::parse_str(key.strip_suffix('/').unwrap_or(key)).is_ok())
}

#[derive(Debug, Clone)]
pub struct Command {
    pub endpoint: Endpoint,
    pub sequence: u32,
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Ack {
    pub sequence: u32,
    pub enabled: bool,
    pub locked: bool,
    pub moving: bool,
    pub seated: bool,
    /// llGetFreeMemory: Mono's lowest free memory since the script started.
    pub free_memory: Option<u32>,
}

impl Ack {
    pub fn parse(value: &str) -> Option<Self> {
        let fields: Vec<_> = value.trim().split('|').collect();
        if !matches!(fields.len(), 5 | 6) {
            return None;
        }
        let flag = |text| match text {
            "0" => Some(false),
            "1" => Some(true),
            _ => None,
        };
        Some(Self {
            sequence: fields[0].parse::<u32>().ok().filter(|n| *n > 0 && *n <= i32::MAX as u32)?,
            enabled: flag(fields[1])?,
            locked: flag(fields[2])?,
            moving: flag(fields[3])?,
            seated: flag(fields[4])?,
            // A script's whole memory is 65536 bytes in Mono.
            free_memory: match fields.get(5) {
                Some(field) => Some(field.parse::<u32>().ok().filter(|n| *n <= 65_536)?),
                None => None,
            },
        })
    }
}

#[derive(Default)]
struct Failures {
    first: Option<std::time::Instant>,
    timeouts: u64,
    other: u64,
}
impl Failures {
    fn record(&mut self, timeout: bool) {
        if self.first.is_none() {
            self.first = Some(std::time::Instant::now());
            log::warn!("Heartcore bridge: HTTP {} failure", if timeout { "timeout" } else { "connection" });
        }
        if timeout {
            self.timeouts += 1;
        } else {
            self.other += 1;
        }
        if (self.timeouts + self.other).is_power_of_two() && self.timeouts + self.other >= 8 {
            self.report("still unreachable");
        }
    }
    fn report(&self, reason: &str) {
        if let Some(first) = self.first {
            log::info!(
                "Heartcore bridge: {reason}, {} timeouts and {} connection failures over {} ms",
                self.timeouts,
                self.other,
                first.elapsed().as_millis()
            );
        }
    }
}
type Errors = parking_lot::Mutex<Failures>;
static CONTROL: std::sync::LazyLock<Errors> = std::sync::LazyLock::new(Errors::default);
static QUERY: std::sync::LazyLock<Errors> = std::sync::LazyLock::new(Errors::default);
fn recovered(errors: &Errors) {
    std::mem::take(&mut *errors.lock()).report("HTTP responding again");
}

fn transport_failure(error: reqwest::Error) -> String {
    failure(&CONTROL, error)
}
fn failure(errors: &Errors, error: reqwest::Error) -> String {
    // A reqwest error can contain the private URL. Only classify its flags;
    // never format it, its source chain or the HTTP response body.
    errors.lock().record(error.is_timeout());
    if error.is_timeout() {
        aurora_i18n::tr!("bridge-request-timeout").into()
    } else {
        aurora_i18n::tr!("bridge-request-connection").into()
    }
}

/// True for the failures transport_failure reports: no HTTP reply at all.
/// Any HTTP status or body came from a live script (or its simulator).
pub fn unreachable(error: &str) -> bool {
    error == aurora_i18n::tr!("bridge-request-timeout") || error == aurora_i18n::tr!("bridge-request-connection")
}

/// The controller never answers 404, and query.lsl only with the body
/// "unavailable": any other 404 is the simulator's, for an HTTP-in URL that
/// no longer exists (the worn bridge left the region, or the region restarted).
fn gone_failure() -> String {
    log::info!("Heartcore bridge: HTTP-in URL gone (HTTP 404)");
    aurora_i18n::tr!("bridge-request-gone").into()
}

/// True for the failure gone_failure reports: wait for the script's new URL.
pub fn gone(error: &str) -> bool {
    error == aurora_i18n::tr!("bridge-request-gone")
}

fn decode_ack(bytes: &[u8], sequence: u32) -> Result<Ack, String> {
    let ack = std::str::from_utf8(bytes)
        .ok()
        .and_then(Ack::parse)
        .ok_or_else(|| aurora_i18n::tr!("bridge-request-response").to_owned())?;
    if ack.sequence != sequence {
        return Err(aurora_i18n::tr!("bridge-request-sequence").into());
    }
    Ok(ack)
}

fn http() -> Result<&'static reqwest::Client, String> {
    // No redirect may forward the private token to another endpoint.
    static HTTP: OnceLock<Result<reqwest::Client, ()>> = OnceLock::new();
    let http = HTTP
        .get_or_init(|| {
            // The capabilities' trust (sim_tls.rs): a certificate of Linden
            // Lab's CA whatever its name, as the Legacy Viewer's llcorehttp,
            // or a public one valid for this host or another Linden name.
            // A public certificate of any other domain is refused.
            let tls = crate::simulator_tls().map_err(|_| ())?;
            aurora_proxy::http_client(|b| {
                b.user_agent(aurora_version::user_agent())
                    .redirect(reqwest::redirect::Policy::none())
                    .tls_backend_preconfigured(tls)
                    .timeout(Duration::from_secs(8))
            })
            .map_err(|_| ())
        })
        .as_ref()
        .map_err(|_| aurora_i18n::tr!("bridge-request-failed").to_owned())?;
    Ok(http)
}

pub async fn send(command: Command) -> Result<Ack, String> {
    let failed = || aurora_i18n::tr!("bridge-request-failed").to_owned();
    if !valid_url(&command.endpoint.url) || command.endpoint.token.is_nil() || command.sequence == 0 || command.sequence > i32::MAX as u32 {
        return Err(failed());
    }
    let http = http()?;
    let mut response = http
        .post(&command.endpoint.url)
        .header("Content-Type", "text/plain; charset=utf-8")
        .body(format!(
            "lock|{}|{}|{}",
            command.endpoint.token,
            command.sequence,
            u8::from(command.enabled)
        ))
        .send()
        .await
        .map_err(transport_failure)?;
    if !response.status().is_success() {
        recovered(&CONTROL);
        let status = response.status().as_u16();
        if status == 404 {
            return Err(gone_failure());
        }
        log::warn!("Heartcore bridge: HTTP status {status}");
        return Err(aurora_i18n::tr!("bridge-request-http", status = status.to_string()));
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(transport_failure)? {
        if bytes.len() + chunk.len() > 256 {
            return Err(aurora_i18n::tr!("bridge-request-response").into());
        }
        bytes.extend_from_slice(&chunk);
    }
    recovered(&CONTROL);
    decode_ack(&bytes, command.sequence)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_replies_distinguish_malformed_state_from_a_wrong_sequence() {
        assert_eq!(decode_ack(b"42|1|0|1|0", 42).expect("current command").sequence, 42);
        for bytes in [b"broken".as_slice(), b"42|1|0".as_slice(), b"\xff".as_slice()] {
            assert_eq!(
                decode_ack(bytes, 42).expect_err("malformed"),
                aurora_i18n::tr!("bridge-request-response")
            );
        }
        assert_eq!(
            decode_ack(b"41|1|0|1|0", 42).expect_err("old reply"),
            aurora_i18n::tr!("bridge-request-sequence")
        );
    }

    #[test]
    fn transport_diagnostics_never_include_the_private_url_from_reqwest() {
        let error = crate::test_http_client()
            .get("not a URL")
            .build()
            .expect_err("invalid builder")
            .with_url(reqwest::Url::parse("https://private.example/synthetic-private-path").expect("synthetic URL"));
        let message = transport_failure(error);
        assert_eq!(message, aurora_i18n::tr!("bridge-request-connection"));
        assert!(!message.contains("private.example") && !message.contains("synthetic-private-path"));
    }

    #[test]
    fn a_dead_http_in_url_is_told_apart_from_other_failures() {
        let message = gone_failure();
        assert!(gone(&message) && !unreachable(&message));
        assert!(!gone(&aurora_i18n::tr!("bridge-request-http", status = "500".to_string())));
        assert!(!gone(aurora_i18n::tr!("bridge-request-timeout")));
    }

    #[test]
    fn bridge_endpoint_and_debug_reject_disclosure_and_foreign_urls() {
        let path = "/cap/11111111-1111-4111-8111-111111111111";
        assert!(valid_url(&format!("https://sim.example.agni.lindenlab.com:12043{path}")));
        for host in ["simhost-example.agni.secondlife.io", "simhost-example.aditi.secondlife.io"] {
            assert!(valid_url(&format!("https://{host}:12043{path}")));
            assert!(valid_url(&format!("https://{host}:12043{path}/")));
        }
        for host in [
            "http://sim.agni.lindenlab.com",
            "https://localhost",
            "https://127.0.0.1",
            "https://lindenlab.com.evil.example",
            "https://secondlife.io.evil.example",
            "https://agni-secondlife.io",
            "https://secondlife.io",
            "https://user@simhost-example.agni.secondlife.io",
            "https://user@sim.agni.lindenlab.com",
        ] {
            assert!(!valid_url(&format!("{host}{path}")));
        }
        assert!(!valid_url("https://sim.agni.lindenlab.com/cap/x"));
        for tail in ["/extra", "//", "?query", "#fragment"] {
            assert!(!valid_url(&format!("https://simhost-example.agni.secondlife.io:12043{path}{tail}")));
        }
        let endpoint = Endpoint {
            url: format!("https://sim.agni.lindenlab.com{path}"),
            token: Uuid::new_v4(),
        };
        let debug = format!("{endpoint:?}");
        assert!(!debug.contains(&endpoint.url) && !debug.contains(&endpoint.token.to_string()));
    }
    #[test]
    fn acknowledgements_require_all_fields_and_a_valid_sequence() {
        let ack = Ack::parse("42|1|0|1|0").expect("moving reply");
        assert!(ack.enabled && ack.moving && !ack.locked);
        for bad in [
            "0|1|1|0|0",
            "1|1|1|0",
            "1|2|1|0|0",
            "1|1|1|0|0|extra",
            "1|1|1|0|0|0|0",
            "2147483648|1|1|0|0",
        ] {
            assert!(Ack::parse(bad).is_none());
        }
    }
    #[test]
    fn script_memory_margin_is_an_optional_bounded_last_field() {
        let base = "42|0|0|0|0";
        assert_eq!(Ack::parse(base).expect("status without it").free_memory, None);
        let ack = Ack::parse(&format!("{base}|9216")).expect("status");
        assert_eq!(ack.free_memory, Some(9216));
        for bad in ["65537", "-1", "", "x"] {
            assert!(Ack::parse(&format!("{base}|{bad}")).is_none(), "{bad}");
        }
    }
}
