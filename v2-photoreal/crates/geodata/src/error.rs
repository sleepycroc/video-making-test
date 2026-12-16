use std::fmt;

#[derive(Debug)]
pub enum GeoError {
    Http { url: String, detail: String },
    Io(std::io::Error),
    Image(image::ImageError),
    Json(serde_json::Error),
    /// The input data violates an assumption of the pipeline.
    Data(String),
}

impl fmt::Display for GeoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GeoError::Http { url, detail } => write!(f, "HTTP {url}: {detail}"),
            GeoError::Io(e) => write!(f, "io: {e}"),
            GeoError::Image(e) => write!(f, "image: {e}"),
            GeoError::Json(e) => write!(f, "json: {e}"),
            GeoError::Data(m) => write!(f, "data: {m}"),
        }
    }
}

impl std::error::Error for GeoError {}

impl From<std::io::Error> for GeoError {
    fn from(e: std::io::Error) -> Self {
        GeoError::Io(e)
    }
}

impl From<image::ImageError> for GeoError {
    fn from(e: image::ImageError) -> Self {
        GeoError::Image(e)
    }
}

impl From<serde_json::Error> for GeoError {
    fn from(e: serde_json::Error) -> Self {
        GeoError::Json(e)
    }
}

pub type Result<T> = std::result::Result<T, GeoError>;
