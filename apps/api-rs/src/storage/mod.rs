
//! Backend-agnostic storage interface — port of `portal.storage.base`.

pub mod frameio_backend;

use std::collections::HashMap;

use serde_json::Value;

#[derive(Clone, Debug)]
pub struct DestinationConfig {
    pub r#type: String,
    pub data: Value,
}

impl DestinationConfig {
    pub fn new(r#type: &str, data: Value) -> Self {
        Self { r#type: r#type.to_string(), data }
    }
    /// Value of a required string field.
    pub fn require(&self, key: &str) -> Result<String, String> {
        match self.data.get(key).and_then(|v| v.as_str()) {
            Some(s) if !s.is_empty() => Ok(s.to_string()),
            _ => Err(format!("destination config missing '{key}' for type '{}'", self.r#type)),
        }
    }
}

#[derive(Clone, Debug)]
pub struct UploadSession {
    pub destination: DestinationConfig,
    pub backend_data: Value,
}

#[derive(Clone, Debug)]
pub struct UploadChunk {
    pub part: i64,
    pub size: i64,
    pub url: String,
}

#[derive(Clone, Debug)]
pub struct UploadCredentials {
    pub chunks: Vec<UploadChunk>,
    pub headers: HashMap<String, String>,
}

#[derive(Clone, Debug)]
pub struct DownloadURL {
    pub url: String,
}

