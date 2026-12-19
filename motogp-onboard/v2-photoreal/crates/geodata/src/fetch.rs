//! Disk-cached HTTP downloads (every response is kept under `cache/`).

use crate::error::{GeoError, Result};
use std::io::Read;
use std::path::Path;
use std::sync::OnceLock;
use std::time::Duration;

const USER_AGENT: &str = "sleepycroc-geodata/0.1 (motogp-onboard asset builder)";
const ATTEMPTS: u32 = 3;

fn agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        ureq::AgentBuilder::new()
            .user_agent(USER_AGENT)
            .timeout_connect(Duration::from_secs(20))
            .timeout(Duration::from_secs(300))
            .build()
    })
}

pub enum Request<'a> {
    Get(&'a str),
    /// Overpass style `data=<query>` form post.
    PostForm { url: &'a str, data: &'a str },
}

impl Request<'_> {
    fn url(&self) -> &str {
        match self {
            Request::Get(url) | Request::PostForm { url, .. } => url,
        }
    }
}

/// Expected body format; servers answer some failures with HTTP 200 and an HTML page,
/// which must never be cached as data.
#[derive(Clone, Copy)]
pub enum Body {
    Json,
    Jpeg,
    Png,
}

impl Body {
    fn accepts(self, bytes: &[u8]) -> bool {
        match self {
            Body::Json => bytes.first() == Some(&b'{'),
            Body::Jpeg => bytes.starts_with(&[0xFF, 0xD8]),
            Body::Png => bytes.starts_with(&[0x89, b'P', b'N', b'G']),
        }
    }
}

/// Returns the cached body at `path`, downloading it first when missing.
pub fn cached(req: Request<'_>, body: Body, path: &Path) -> Result<Vec<u8>> {
    if let Ok(bytes) = std::fs::read(path) {
        if body.accepts(&bytes) {
            return Ok(bytes);
        }
    }
    let bytes = download(&req)?;
    if !body.accepts(&bytes) {
        let head = String::from_utf8_lossy(&bytes[..bytes.len().min(300)]).into_owned();
        return Err(GeoError::Http { url: req.url().to_string(), detail: format!("unexpected body: {head}") });
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("part");
    std::fs::write(&tmp, &bytes)?;
    std::fs::rename(&tmp, path)?;
    Ok(bytes)
}

fn download(req: &Request<'_>) -> Result<Vec<u8>> {
    let mut last = String::new();
    for attempt in 0..ATTEMPTS {
        let resp = match req {
            Request::Get(url) => agent().get(url).call(),
            Request::PostForm { url, data } => agent().post(url).send_form(&[("data", data)]),
        };
        match resp {
            Ok(r) => {
                let mut body = Vec::new();
                r.into_reader().read_to_end(&mut body)?;
                return Ok(body);
            }
            Err(ureq::Error::Status(code @ (400 | 404), _)) => {
                return Err(GeoError::Http { url: req.url().to_string(), detail: format!("status {code}") });
            }
            Err(e) => last = e.to_string(),
        }
        std::thread::sleep(Duration::from_millis(1000 << attempt));
    }
    Err(GeoError::Http { url: req.url().to_string(), detail: last })
}
