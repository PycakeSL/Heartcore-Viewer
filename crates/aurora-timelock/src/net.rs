//! The time network's servers: the time now, and the key of a round. A server
//! can be silent; it cannot lie, since every answer carries the network's
//! signature (`beacon::verify`). Nothing in a request tells who asks: no name
//! of the viewer, and a lock's round is asked for once its time came.

use crate::{
    Lock,
    beacon::{self, Signature},
};
use std::time::Duration;
use tokio::{task::JoinSet, time::Instant};

const SERVERS: [&str; 4] = [
    "https://api.drand.sh",
    "https://api2.drand.sh",
    "https://api3.drand.sh",
    "https://drand.cloudflare.com",
];
const LIMIT: Duration = Duration::from_secs(10);
/// How long the slower servers get to give a newer time, after a first answer.
const PATIENCE: Duration = Duration::from_secs(1);
const MAX_ANSWER: usize = 4 * 1024;
/// How many moments of a random date are asked for at once.
const TOGETHER: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error("the network has not published this key yet")]
    TooEarly,
    #[error("no server of the time network answered")]
    Offline,
}

#[derive(serde::Deserialize)]
struct Answer {
    round: u64,
    signature: String,
}

/// 48 bytes in hexadecimal, as the servers write a key.
pub fn signature(text: &str) -> Option<Signature> {
    let mut out = [0; beacon::SIGNATURE];
    (text.len() == 2 * out.len() && text.is_ascii()).then_some(())?;
    for (index, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[2 * index..2 * index + 2], 16).ok()?;
    }
    Some(out)
}

/// A key as the servers write it: what [`signature`] reads.
pub fn written(signature: &Signature) -> String {
    signature.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub struct Network {
    servers: Vec<String>,
}

impl Default for Network {
    fn default() -> Self {
        Self {
            servers: SERVERS.map(str::to_owned).to_vec(),
        }
    }
}

/// One server's answer for a round (`None`: the latest), checked.
async fn ask(client: reqwest::Client, server: String, round: Option<u64>) -> Result<(u64, Signature), Error> {
    let wanted = round.map_or_else(|| "latest".to_owned(), |round| round.to_string());
    let request = client.get(format!("{server}/{}/public/{wanted}", beacon::CHAIN));
    let mut response = request.send().await.map_err(|_| Error::Offline)?;
    // "Too Early", or not found, for a round of the future
    if round.is_some() && matches!(response.status().as_u16(), 404 | 425) {
        return Err(Error::TooEarly);
    }
    let mut body = Vec::new();
    while let Some(part) = response.chunk().await.map_err(|_| Error::Offline)? {
        body.extend_from_slice(&part);
        if body.len() > MAX_ANSWER {
            return Err(Error::Offline);
        }
    }
    let answer: Answer = serde_json::from_slice(&body).map_err(|_| Error::Offline)?;
    let signature = signature(&answer.signature).ok_or(Error::Offline)?;
    let sound = round.is_none_or(|round| round == answer.round) && beacon::verify(answer.round, &signature);
    if !sound {
        log::warn!("time lock: a server of the time network gave a wrong signature");
        return Err(Error::Offline);
    }
    Ok((answer.round, signature))
}

impl Network {
    #[cfg(test)]
    fn local(servers: Vec<String>) -> Self {
        Self { servers }
    }

    /// Every server at once.
    fn ask(&self, round: Option<u64>) -> Result<JoinSet<Result<(u64, Signature), Error>>, Error> {
        let client = aurora_proxy::http_client(|builder| builder.timeout(LIMIT)).map_err(|_| Error::Offline)?;
        let mut asked = JoinSet::new();
        for server in &self.servers {
            asked.spawn(ask(client.clone(), server.clone(), round));
        }
        Ok(asked)
    }

    /// The time now, up to three seconds late: the newest round anyone gave.
    pub async fn now(&self) -> Result<u64, Error> {
        let (mut asked, mut newest) = (self.ask(None)?, None);
        let mut until = Instant::now() + 2 * LIMIT;
        while let Ok(Some(answer)) = tokio::time::timeout_at(until, asked.join_next()).await {
            if let Ok(Ok((round, _))) = answer {
                if newest.is_none() {
                    until = Instant::now() + PATIENCE;
                }
                newest = newest.max(Some(round));
            }
        }
        newest.map(beacon::time_of).ok_or(Error::Offline)
    }

    /// The signature of a round: the first right answer.
    pub async fn key(&self, round: u64) -> Result<Signature, Error> {
        let (mut asked, mut early) = (self.ask(Some(round))?, false);
        while let Some(answer) = asked.join_next().await {
            match answer {
                Ok(Ok((_, signature))) => return Ok(signature),
                Ok(Err(Error::TooEarly)) => early = true,
                _ => {}
            }
        }
        Err(if early { Error::TooEarly } else { Error::Offline })
    }

    async fn key_of(&self, lock: &Lock, after: u64) -> Result<Asked, Error> {
        let now = self.now().await?;
        let next = |after| lock.round_after(after).filter(|round| beacon::time_of(*round) <= now);
        if lock.earliest().is_none() {
            let round = next(after).ok_or(Error::TooEarly)?;
            let key = Some((round, self.key(round).await?));
            return Ok(Asked { key, last: round });
        }
        // a random date can have hundreds of moments to try: a few at a time,
        // each of one server, and of all of them when that one fails
        let client = aurora_proxy::http_client(|builder| builder.timeout(LIMIT)).map_err(|_| Error::Offline)?;
        let mut last = after;
        loop {
            let mut asked = Vec::new();
            for server in self.servers.iter().cycle().take(TOGETHER) {
                let Some(round) = next(last) else { break };
                asked.push((round, tokio::spawn(ask(client.clone(), server.clone(), Some(round)))));
                last = round;
            }
            if asked.is_empty() {
                return Ok(Asked { key: None, last });
            }
            for (round, answer) in asked {
                let signature = match answer.await {
                    Ok(Ok((_, signature))) => signature,
                    _ => self.key(round).await?,
                };
                if lock.fits(&signature) {
                    let key = Some((round, signature));
                    return Ok(Asked { key, last: round });
                }
            }
        }
    }
}

/// Run one question on the caller's thread: the Unlocker's, and the viewer's
/// background threads.
pub fn wait<T>(question: impl Future<Output = Result<T, Error>>) -> Result<T, Error> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| Error::Offline)?;
    runtime.block_on(question)
}

/// A key that was found: its round, then the key itself.
pub type Found = (u64, Signature);

/// What asking for the key of a lock gave.
#[derive(Debug, PartialEq, Eq)]
pub struct Asked {
    /// The round that opens it and its signature. `None`: a random date whose
    /// moment has not come.
    pub key: Option<Found>,
    /// The last round tried: the next question can start after it.
    pub last: u64,
}

/// The key of a lock's date, or of a random date's moment among those after the
/// round `after`. Each is asked for only once the network says that its time
/// came. Waits for the network: never on the frame.
pub fn key_of(lock: &Lock, after: u64) -> Result<Asked, Error> {
    wait(Network::default().key_of(lock, after))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Rules, beacon::tests::round_1000};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    /// A server of this computer that always gives the same answer.
    async fn server(status: &str, body: String) -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let answer = format!(
            "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let mut seen = [0; 2048];
                let read = stream.read(&mut seen).await.unwrap_or(0);
                let request = String::from_utf8_lossy(&seen[..read]).to_ascii_lowercase();
                assert!(!request.contains("user-agent") && !request.contains("heartcore"), "{request}");
                let _ = stream.write_all(answer.as_bytes()).await;
            }
        });
        address
    }

    fn answer(round: u64, signature: &Signature) -> String {
        let signature = written(signature);
        format!(r#"{{"round":{round},"randomness":"00","signature":"{signature}"}}"#)
    }

    #[tokio::test]
    async fn one_honest_server_is_enough() {
        let mut wrong = round_1000();
        wrong[30] ^= 1;
        let servers = vec![
            server("200 OK", answer(1000, &wrong)).await,
            server("502 Bad Gateway", "<html>".to_owned()).await,
            server("200 OK", answer(1000, &round_1000())).await,
            "http://127.0.0.1:1".to_owned(),
        ];
        let network = Network::local(servers);
        assert_eq!(network.key(1000).await, Ok(round_1000()));
        assert_eq!(network.now().await, Ok(beacon::time_of(1000)));
        assert_eq!(network.key(1001).await, Err(Error::Offline), "a true answer to another question");
    }

    #[tokio::test]
    async fn a_lying_server_gives_no_time_and_no_key() {
        let future = server("200 OK", answer(99_999_999, &round_1000())).await;
        let network = Network::local(vec![future, server("200 OK", "x".repeat(MAX_ANSWER + 1)).await]);
        assert_eq!(network.now().await, Err(Error::Offline));
        assert_eq!(network.key(99_999_999).await, Err(Error::Offline));
    }

    #[tokio::test]
    async fn a_round_of_the_future_is_too_early() {
        let servers = vec!["http://127.0.0.1:1".to_owned(), server("425 Too Early", String::new()).await];
        assert_eq!(Network::local(servers).key(1000).await, Err(Error::TooEarly));
    }

    #[tokio::test]
    async fn a_random_date_is_found_among_the_moments_that_have_passed() {
        use crate::file::tests::quick_random;
        // the only round whose signature this server has is also its time
        let network = Network::local(vec![server("200 OK", answer(1000, &round_1000())).await]);
        let key = Some((1000, round_1000()));
        assert_eq!(network.key_of(&quick_random(1000), 990).await, Ok(Asked { key, last: 1000 }));
        // 1020 has not come: 1000 is tried, and not asked for again
        let later = quick_random(1020);
        assert_eq!(network.key_of(&later, 990).await, Ok(Asked { key: None, last: 1000 }));
        assert_eq!(network.key_of(&later, 1000).await, Ok(Asked { key: None, last: 1000 }));
        // no answer for 980 is no "not yet"
        assert_eq!(network.key_of(&later, 0).await, Err(Error::Offline));
    }

    #[test]
    fn a_signature_is_96_digits() {
        assert_eq!(signature(&"0f".repeat(48)), Some([15; 48]));
        assert_eq!(signature(&written(&round_1000())), Some(round_1000()));
        for wrong in ["0f".repeat(47), "0g".repeat(48), "é".repeat(48), String::new()] {
            assert_eq!(signature(&wrong), None);
        }
    }

    /// The real network, a minute long: `cargo test --workspace
    /// the_real_network -- --ignored`.
    #[test]
    #[ignore = "needs the internet and a minute"]
    fn the_real_network_opens_a_lock_at_its_date_and_not_before() {
        let network = Network::default();
        let now = wait(network.now()).unwrap();
        let rules = Rules {
            name: String::new(),
            now,
            opens: now + crate::SHORTEST,
            earliest: None,
            safety_hours: 24,
            keyholder: None,
        };
        let lock = Lock::make("a real one", &rules).unwrap();
        let round = lock.round_after(0).unwrap();
        assert_eq!(wait(network.key(round)), Err(Error::TooEarly));
        assert_eq!(key_of(&lock, 0), Err(Error::TooEarly));
        let mut answer = Err(Error::TooEarly);
        for _ in 0..80 {
            std::thread::sleep(Duration::from_secs(1));
            answer = key_of(&lock, 0);
            if answer.is_ok() {
                break;
            }
        }
        let (_, key) = answer.unwrap().key.unwrap();
        assert_eq!(*lock.open_by_date(&key).unwrap().text, "a real one");
    }

    /// The real network: `cargo test --workspace the_real_network --
    /// --ignored --nocapture`.
    #[test]
    #[ignore = "needs the internet"]
    fn the_real_network_finds_the_moment_of_a_random_date_a_year_long() {
        // a year that is over: any of its 366 days can be the one
        let rules = Rules {
            name: String::new(),
            now: 1_700_000_000,
            opens: 1_700_000_000 + crate::LONGEST,
            earliest: Some(1_700_000_000),
            safety_hours: 24,
            keyholder: None,
        };
        let lock = Lock::make("a random date", &rules).unwrap();
        let start = Instant::now();
        let (round, key) = key_of(&lock, 0).unwrap().key.unwrap();
        println!("found at {} in {:?}", crate::words::date(beacon::time_of(round)), start.elapsed());
        assert_eq!(*lock.open_by_date(&key).unwrap().text, "a random date");
    }
}
