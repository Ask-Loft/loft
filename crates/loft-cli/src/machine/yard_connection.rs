//! Verify a local Yard instance before sending any credentials or activity. A fresh
//! connection never inherits the result of an earlier probe, even at the same port.
use crate::machine::network::{Delivery, LocalStream, local_stream};
use hmac::{Hmac, Mac};
use sha2::Sha256;
use std::io::{self, Read, Write};
use std::time::{Duration, Instant};

pub fn yard_proof(token: &str, instance: &str, challenge: &str) -> String {
    let mut mac =
        Hmac::<Sha256>::new_from_slice(token.as_bytes()).expect("HMAC accepts every key length");
    mac.update(b"yard-health-v1\0");
    mac.update(instance.as_bytes());
    mac.update(b"\0");
    mac.update(challenge.as_bytes());
    format!("{:x}", mac.finalize().into_bytes())
}

pub enum ProbeFailure {
    Unknown,
    Unresponsive,
    Mismatch,
}

pub struct LocalServer {
    stream: LocalStream,
    port: u16,
    until: Instant,
    token: String,
}

impl LocalServer {
    fn connect(port: u16, token: &str, left: Duration) -> Option<Self> {
        let until = Instant::now() + left;
        let stream = local_stream(port, left).ok()?;
        Some(Self {
            stream,
            port,
            until,
            token: token.to_owned(),
        })
    }

    fn fetch(&mut self, path: &str, headers: &str) -> Option<serde_json::Value> {
        let request = format!(
            "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n{headers}\r\n\r\n",
            self.port
        );
        self.send(request.as_bytes()).ok()?;
        let (status, bytes) = self.receive(4096).ok()?;
        if status != 200 {
            return None;
        }
        serde_json::from_slice(&bytes).ok()
    }

    /// Legacy servers cannot authenticate. Their public version response is evidence
    /// only for refusing incompatible writes, never permission to post.
    pub fn answers_version(port: u16) -> bool {
        Self::connect(port, "", Duration::from_secs(1))
            .and_then(|mut server| server.fetch("/api/version", "Connection: close"))
            .is_some_and(|value| value["loft"].is_string() && value["protocol"].is_number())
    }

    pub fn verify(
        port: u16,
        version: &str,
        instance: &str,
        token: &str,
        left: Duration,
    ) -> Result<Self, ProbeFailure> {
        if token.is_empty() || token.contains(['\n', '\r']) || instance.is_empty() {
            return Err(ProbeFailure::Unknown);
        }
        let budget = left.min(Duration::from_secs(1));
        let mut server = Self::connect(port, token, budget).ok_or(ProbeFailure::Unresponsive)?;
        let challenge = uuid::Uuid::new_v4().simple().to_string();
        let value = server
            .fetch("/api/health", &format!("Yard-Challenge: {challenge}"))
            .ok_or(ProbeFailure::Unresponsive)?;
        server.until += left.saturating_sub(budget);
        (value["instance"] == instance
            && value["version"] == version
            && value["proof"] == yard_proof(token, instance, &challenge))
        .then_some(server)
        .ok_or(ProbeFailure::Mismatch)
    }

    pub fn post(mut self, path: &str, body: &[u8]) -> Delivery {
        if !matches!(path, "/api/events" | "/api/heard" | "/api/register") {
            return Delivery::Unreached;
        }
        let head = format!(
            "POST {path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nAuthorization: Bearer {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            self.port,
            self.token,
            body.len()
        );
        match self
            .send(head.as_bytes())
            .and_then(|()| self.send(body))
            .and_then(|()| self.receive(1 << 20))
        {
            Ok((status, answer)) => Delivery::Answered(status, answer),
            Err(error) => Delivery::Unanswered(error.to_string()),
        }
    }

    fn send(&mut self, mut bytes: &[u8]) -> io::Result<()> {
        while !bytes.is_empty() {
            self.stream
                .set_write_timeout(Some(self.until.saturating_duration_since(Instant::now())))?;
            let n = self.stream.write(bytes)?;
            if n == 0 {
                return Err(io::ErrorKind::WriteZero.into());
            }
            bytes = &bytes[n..];
        }
        Ok(())
    }

    fn receive(&mut self, limit: usize) -> io::Result<(u16, Vec<u8>)> {
        let mut buf = Vec::new();
        let mut chunk = [0; 4096];
        let mut expected = None;
        loop {
            self.stream
                .set_read_timeout(Some(self.until.saturating_duration_since(Instant::now())))?;
            let n = self.stream.read(&mut chunk)?;
            if n == 0 {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            buf.extend_from_slice(&chunk[..n]);
            if expected.is_none() {
                expected = response_size(&buf, limit)?;
            }
            if let Some((status, head, length)) = expected
                && buf.len() >= head + length
            {
                return Ok((status, buf[head..head + length].to_vec()));
            }
        }
    }
}

fn response_size(bytes: &[u8], limit: usize) -> io::Result<Option<(u16, usize, usize)>> {
    let invalid = io::ErrorKind::InvalidData;
    let mut headers = [httparse::EMPTY_HEADER; 32];
    let mut response = httparse::Response::new(&mut headers);
    let httparse::Status::Complete(head) = response.parse(bytes).map_err(|_| invalid)? else {
        if bytes.len() > 8192 {
            return Err(invalid.into());
        }
        return Ok(None);
    };
    if head > 8192
        || response
            .headers
            .iter()
            .any(|h| h.name.eq_ignore_ascii_case("transfer-encoding"))
    {
        return Err(invalid.into());
    }
    let length = content_length(response.headers, limit)?;
    Ok(Some((response.code.ok_or(invalid)?, head, length)))
}

fn content_length(headers: &[httparse::Header<'_>], limit: usize) -> io::Result<usize> {
    let invalid = io::ErrorKind::InvalidData;
    let mut lengths = headers
        .iter()
        .filter(|h| h.name.eq_ignore_ascii_case("content-length"));
    let length = lengths
        .next()
        .and_then(|h| std::str::from_utf8(h.value).ok()?.parse::<usize>().ok())
        .filter(|n| *n <= limit)
        .ok_or(invalid)?;
    if lengths.next().is_some() {
        return Err(invalid.into());
    }
    Ok(length)
}
