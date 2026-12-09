//! Durable recording definitions, calendar expansion, storage and native audio writers.
pub mod calendar;
pub mod capture;
pub mod codec;
mod entities;
mod format;
mod migrations;
pub mod model;
pub mod store;
pub use format::RecordingFormat;
pub use model::*;
pub use store::Store;

#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct Error(pub String);
pub type Result<T> = std::result::Result<T, Error>;
impl From<sea_orm::DbErr> for Error {
    fn from(value: sea_orm::DbErr) -> Self {
        Self(value.to_string())
    }
}
impl From<std::io::Error> for Error {
    fn from(value: std::io::Error) -> Self {
        Self(value.to_string())
    }
}
pub fn id() -> String {
    uuid::Uuid::new_v4().to_string()
}
pub fn now() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

#[derive(Clone)]
pub struct CaptureBlock {
    pub data: std::sync::Arc<Vec<u8>>,
    pub sample_rate: u32,
    pub center_hz: u32,
    pub generation: u32,
}
