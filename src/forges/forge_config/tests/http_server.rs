use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::forges::ForgeKind;
use crate::forges::forge_config::tests::HttpExchange;

pub(in crate::forges::forge_config::tests) struct HttpServer {
    address: String,
    worker: JoinHandle<Result<(), String>>,
}

impl HttpServer {
    pub(in crate::forges::forge_config::tests) fn start(
        kind: ForgeKind,
        exchanges: Vec<HttpExchange>,
    ) -> Result<Self, String> {
        let listener = TcpListener::bind("127.0.0.1:0").map_err(|error| error.to_string())?;

        listener
            .set_nonblocking(true)
            .map_err(|error| error.to_string())?;

        let address = format!(
            "http://{}",
            listener.local_addr().map_err(|error| error.to_string())?
        );

        let endpoint = address.clone();

        let worker = thread::spawn(move || {
            for exchange in exchanges {
                let deadline = Instant::now() + Duration::from_secs(5);

                let stream = loop {
                    match listener.accept() {
                        Ok((stream, _)) => break stream,
                        Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                            if Instant::now() >= deadline {
                                return Err(format!(
                                    "Missing HTTP request: {} {}",
                                    exchange.method, exchange.path
                                ));
                            }

                            thread::sleep(Duration::from_millis(5));
                        }
                        Err(error) => return Err(error.to_string()),
                    }
                };

                Self::handle(stream, &endpoint, kind, exchange)?;
            }

            Ok(())
        });

        Ok(Self { address, worker })
    }

    pub(in crate::forges::forge_config::tests) fn address(&self) -> &str {
        &self.address
    }

    pub(in crate::forges::forge_config::tests) fn finish(self) -> Result<(), String> {
        self.worker
            .join()
            .map_err(|_| "HTTP test server panicked.".to_string())?
    }

    fn handle(
        stream: TcpStream,
        endpoint: &str,
        kind: ForgeKind,
        exchange: HttpExchange,
    ) -> Result<(), String> {
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .map_err(|error| error.to_string())?;

        stream
            .set_write_timeout(Some(Duration::from_secs(5)))
            .map_err(|error| error.to_string())?;

        let mut reader = BufReader::new(stream);
        let mut first = String::new();

        reader
            .read_line(&mut first)
            .map_err(|error| error.to_string())?;

        let mut parts = first.split_ascii_whitespace();

        let method = parts.next().unwrap_or_default();
        let path = parts.next().unwrap_or_default();

        if method != exchange.method || path != exchange.path {
            return Err(format!(
                "Expected {} {}, received {method} {path}",
                exchange.method, exchange.path
            ));
        }

        let mut length = 0usize;
        let mut authenticated = false;

        loop {
            let mut line = String::new();

            let count = reader
                .read_line(&mut line)
                .map_err(|error| error.to_string())?;

            if count == 0 {
                return Err("Unexpected end of HTTP headers.".to_string());
            }

            if line == "\r\n" {
                break;
            }

            let Some((name, value)) = line.split_once(':') else {
                continue;
            };

            if name.eq_ignore_ascii_case("content-length") {
                length = value
                    .trim()
                    .parse::<usize>()
                    .map_err(|error| error.to_string())?;
            }

            if name.eq_ignore_ascii_case("authorization") {
                let expected = match kind {
                    ForgeKind::Github => "Bearer local-test-token",
                    ForgeKind::Gitea => "token local-test-token",
                };

                authenticated = value.trim() == expected;
            }
        }

        if !authenticated {
            return Err("Missing or invalid forge authorization header.".to_string());
        }

        let mut body = vec![0_u8; length];

        reader
            .read_exact(&mut body)
            .map_err(|error| error.to_string())?;

        let received = if body.is_empty() {
            None
        } else {
            Some(
                serde_json::from_slice::<serde_json::Value>(&body)
                    .map_err(|error| error.to_string())?,
            )
        };

        if received != exchange.request {
            return Err(format!(
                "Unexpected request body for {} {}: {received:?}",
                exchange.method, exchange.path
            ));
        }

        let response = exchange.response.to_string();

        let link = exchange.next.map_or_else(String::new, |path| {
            format!("Link: <{endpoint}{path}>; rel=\"next\"\r\n")
        });

        let payload = format!(
            "HTTP/1.1 {} Test\r\nContent-Type: application/json\r\nContent-Length: {}\r\n{link}Connection: close\r\n\r\n{response}",
            exchange.status,
            response.len(),
        );

        reader
            .get_mut()
            .write_all(payload.as_bytes())
            .map_err(|error| error.to_string())?;

        Ok(())
    }
}
