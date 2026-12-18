#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Message(String),
    #[error("Network error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Discovery error: {0}")]
    Discovery(#[from] mdns_sd::Error),
    #[error("Invalid message: {0}")]
    Json(#[from] serde_json::Error),
}
impl serde::Serialize for Error {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}
pub type ResultOf<T> = Result<T, Error>;
