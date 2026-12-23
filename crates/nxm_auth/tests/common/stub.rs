use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::time::timeout;

/// A simple HTTP response to serve.
#[derive(Debug, Clone)]
pub struct StubResponse {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl StubResponse {
    pub fn ok_json(body: &str) -> Self {
        let body_bytes = body.as_bytes();
        StubResponse {
            status: 200,
            headers: vec![
                ("content-type".to_string(), "application/json".to_string()),
                ("content-length".to_string(), body_bytes.len().to_string()),
                ("connection".to_string(), "close".to_string()),
            ],
            body: body_bytes.to_vec(),
        }
    }

    /// 200 OK with a JSON body but no content-length header (body length unknown).
    pub fn ok_json_no_length(body: &str) -> Self {
        let body_bytes = body.as_bytes();
        StubResponse {
            status: 200,
            headers: vec![
                ("content-type".to_string(), "application/json".to_string()),
                ("connection".to_string(), "close".to_string()),
            ],
            body: body_bytes.to_vec(),
        }
    }

    pub fn redirect(location: &str) -> Self {
        StubResponse {
            status: 302,
            headers: vec![
                ("location".to_string(), location.to_string()),
                ("content-length".to_string(), "0".to_string()),
                ("connection".to_string(), "close".to_string()),
            ],
            body: vec![],
        }
    }

    pub fn not_found() -> Self {
        StubResponse {
            status: 404,
            headers: vec![
                ("content-length".to_string(), "0".to_string()),
                ("connection".to_string(), "close".to_string()),
            ],
            body: vec![],
        }
    }

    pub fn internal_error() -> Self {
        StubResponse {
            status: 500,
            headers: vec![
                ("content-length".to_string(), "0".to_string()),
                ("connection".to_string(), "close".to_string()),
            ],
            body: vec![],
        }
    }

    pub fn large_body(size: usize) -> Self {
        let body = vec![b'a'; size];
        StubResponse {
            status: 200,
            headers: vec![
                ("content-type".to_string(), "application/json".to_string()),
                ("content-length".to_string(), size.to_string()),
                ("connection".to_string(), "close".to_string()),
            ],
            body,
        }
    }

    pub fn large_body_no_length(size: usize) -> Self {
        let body = vec![b'a'; size];
        StubResponse {
            status: 200,
            headers: vec![
                ("content-type".to_string(), "application/json".to_string()),
                ("connection".to_string(), "close".to_string()),
            ],
            body,
        }
    }

    fn to_http_response(&self) -> Vec<u8> {
        let mut response = Vec::new();
        response.extend_from_slice(format!("HTTP/1.1 {} \r\n", self.status).as_bytes());
        for (name, value) in &self.headers {
            response.extend_from_slice(format!("{}: {}\r\n", name, value).as_bytes());
        }
        response.extend_from_slice(b"\r\n");
        response.extend_from_slice(&self.body);
        response
    }
}

pub struct StubServer {
    listener: Option<TcpListener>,
    addr: std::net::SocketAddr,
    responses: HashMap<String, StubResponse>,
    request_counts: HashMap<String, Arc<AtomicUsize>>,
    handle: Option<tokio::task::JoinHandle<()>>,
}

impl StubServer {
    pub async fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let addr = listener.local_addr()?;
        Ok(StubServer {
            listener: Some(listener),
            addr,
            responses: HashMap::new(),
            request_counts: HashMap::new(),
            handle: None,
        })
    }

    pub fn base_url(&self) -> String {
        format!("http://{}", self.addr)
    }

    pub fn url(&self, path: &str) -> String {
        format!("{}{}", self.base_url(), path)
    }

    pub fn respond(&mut self, path: &str, response: StubResponse) {
        self.responses.insert(path.to_string(), response);
        self.request_counts
            .entry(path.to_string())
            .or_insert_with(|| Arc::new(AtomicUsize::new(0)));
    }

    pub fn request_count(&self, path: &str) -> usize {
        self.request_counts
            .get(path)
            .map(|c| c.load(Ordering::Relaxed))
            .unwrap_or(0)
    }

    pub fn start(&mut self) {
        let listener = match self.listener.take() {
            Some(l) => l,
            None => return,
        };
        let responses = self.responses.clone();
        let request_counts = self.request_counts.clone();
        let handle = tokio::spawn(async move {
            loop {
                let (mut socket, _) = match listener.accept().await {
                    Ok(s) => s,
                    Err(_) => break,
                };
                let responses = responses.clone();
                let request_counts = request_counts.clone();
                tokio::spawn(async move {
                    let mut buf = vec![0u8; 4096];
                    let n = match timeout(Duration::from_secs(2), socket.read(&mut buf)).await {
                        Ok(Ok(n)) => n,
                        _ => return,
                    };
                    if n == 0 {
                        return;
                    }
                    buf.truncate(n);
                    let request = String::from_utf8_lossy(&buf);
                    let path = request
                        .lines()
                        .next()
                        .and_then(|line| line.split_whitespace().nth(1))
                        .unwrap_or("/");
                    if let Some(count) = request_counts.get(path) {
                        count.fetch_add(1, Ordering::Relaxed);
                    }
                    let response = responses
                        .get(path)
                        .cloned()
                        .unwrap_or_else(StubResponse::not_found);
                    let http_response = response.to_http_response();
                    let _ = socket.write_all(&http_response).await;
                    let _ = socket.shutdown().await;
                });
            }
        });
        self.handle = Some(handle);
    }

    pub async fn stop(mut self) {
        if let Some(handle) = self.handle.take() {
            handle.abort();
        }
    }
}

pub struct SecondServer {
    listener: Option<TcpListener>,
    addr: std::net::SocketAddr,
    request_count: Arc<AtomicUsize>,
    handle: Option<tokio::task::JoinHandle<()>>,
}

impl SecondServer {
    pub async fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let addr = listener.local_addr()?;
        Ok(SecondServer {
            listener: Some(listener),
            addr,
            request_count: Arc::new(AtomicUsize::new(0)),
            handle: None,
        })
    }

    pub fn base_url(&self) -> String {
        format!("http://{}", self.addr)
    }

    pub fn request_count(&self) -> usize {
        self.request_count.load(Ordering::Relaxed)
    }

    pub fn start(&mut self) {
        let listener = match self.listener.take() {
            Some(l) => l,
            None => return,
        };
        let request_count = self.request_count.clone();
        let handle = tokio::spawn(async move {
            loop {
                let (mut socket, _) = match listener.accept().await {
                    Ok(s) => s,
                    Err(_) => break,
                };
                let request_count = request_count.clone();
                tokio::spawn(async move {
                    let mut buf = vec![0u8; 4096];
                    let n = match timeout(Duration::from_secs(2), socket.read(&mut buf)).await {
                        Ok(Ok(n)) => n,
                        _ => return,
                    };
                    if n == 0 {
                        return;
                    }
                    request_count.fetch_add(1, Ordering::Relaxed);
                    let response = StubResponse::ok_json(r#"{"keys":[]}"#);
                    let http_response = response.to_http_response();
                    let _ = socket.write_all(&http_response).await;
                    let _ = socket.shutdown().await;
                });
            }
        });
        self.handle = Some(handle);
    }

    pub async fn stop(mut self) {
        if let Some(handle) = self.handle.take() {
            handle.abort();
        }
    }
}
