//! Embedding provider selection and the remote HTTP backend.
//!
//! The shipped default is the local ONNX model. `MESH_EMBED_PROVIDER=openai`
//! targets any OpenAI-compatible `/v1/embeddings` endpoint, while
//! `MESH_EMBED_PROVIDER=opencode-go` presets OpenCode Go's endpoint and key
//! variable. Configuration is read from the process environment so the search,
//! refresh and warm-up entry points all agree, including inside an embedding
//! worker thread where only primitive values cross the boundary.
//!
//! Vectors are always compared via [`crate::embeddings::Embedder::dim`] and
//! the stored model id, so changing provider or model rebuilds the index once
//! and later refreshes only embed chunks whose text hash changed.

use std::path::Path;
use std::thread;
use std::time::Duration;

use serde_json::Value;

use crate::embeddings::{Embedder, ONNX_MODEL_ID, OnnxEmbedder};
use crate::{MyError, Result};

pub const ENV_PROVIDER: &str = "MESH_EMBED_PROVIDER";
pub const ENV_URL: &str = "MESH_EMBED_URL";
pub const ENV_MODEL: &str = "MESH_EMBED_MODEL";
pub const ENV_KEY: &str = "MESH_EMBED_API_KEY";
pub const ENV_KEY_ENV: &str = "MESH_EMBED_API_KEY_ENV";
pub const ENV_DIM: &str = "MESH_EMBED_DIM";
pub const ENV_BATCH: &str = "MESH_EMBED_BATCH";

pub const OPENCODE_GO_URL: &str = "https://opencode.ai/inference/go/openai/v1/embeddings";
const DEFAULT_KEY_ENV: &str = "OPENCODE_API_KEY";
const DEFAULT_MODEL: &str = "text-embedding-3-small";
const DEFAULT_BATCH: usize = 64;
const RETRY_ATTEMPTS: u32 = 4;
const REQUEST_TIMEOUT_SECS: u64 = 120;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProviderKind {
    Onnx,
    OpenAi,
    OpenCodeGo,
}

/// Resolved provider settings. The API key is read from the environment,
/// never from a config file, so it stays out of the repository.
pub struct EmbedConfig {
    pub kind: ProviderKind,
    pub url: String,
    pub model: String,
    pub api_key: String,
    /// Explicitly declared dimension. When absent, a known model's dimension
    /// is used and an unknown one is probed with a single tiny request.
    pub dim: Option<usize>,
    pub batch: usize,
}

/// Debug output redacts the key so config dumps never disclose credentials.
impl std::fmt::Debug for EmbedConfig {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("EmbedConfig")
            .field("kind", &self.kind)
            .field("url", &self.url)
            .field("model", &self.model)
            .field(
                "api_key",
                &if self.api_key.is_empty() {
                    "none"
                } else {
                    "set"
                },
            )
            .field("dim", &self.dim)
            .field("batch", &self.batch)
            .finish()
    }
}

impl EmbedConfig {
    /// Read provider settings from a lookup function. Keeping this separate
    /// from `std::env` makes the resolution rules unit-testable.
    pub fn from_vars(get: impl Fn(&str) -> Option<String>) -> Result<Self> {
        let raw = get(ENV_PROVIDER).unwrap_or_default();
        let kind = match raw.trim().to_ascii_lowercase().as_str() {
            "" | "onnx" | "local" => ProviderKind::Onnx,
            "openai" | "http" => ProviderKind::OpenAi,
            "opencode" | "opencode-go" | "opencode_go" => ProviderKind::OpenCodeGo,
            other => {
                return Err(MyError::String(format!(
                    "unknown {ENV_PROVIDER} '{other}' (use onnx, openai or opencode-go)"
                )));
            }
        };

        let default_url = if kind == ProviderKind::OpenCodeGo {
            Some(OPENCODE_GO_URL)
        } else {
            None
        };
        let url = get(ENV_URL)
            .or_else(|| default_url.map(str::to_string))
            .unwrap_or_default();
        let model = get(ENV_MODEL).unwrap_or_else(|| DEFAULT_MODEL.to_string());

        if kind != ProviderKind::Onnx {
            if url.trim().is_empty() {
                return Err(MyError::String(format!(
                    "set {ENV_URL} when using a remote embedding provider"
                )));
            }
            if model.trim().is_empty() {
                return Err(MyError::String(format!(
                    "set {ENV_MODEL} when using a remote embedding provider"
                )));
            }
        }

        let key_var = get(ENV_KEY_ENV)
            .filter(|name| !name.trim().is_empty())
            .unwrap_or_else(|| DEFAULT_KEY_ENV.to_string());
        let api_key = get(ENV_KEY).or_else(|| get(&key_var)).unwrap_or_default();
        if kind == ProviderKind::OpenCodeGo && api_key.is_empty() {
            return Err(MyError::String(format!(
                "OpenCode Go embeddings need an API key: set {key_var} or {ENV_KEY}"
            )));
        }

        let dim = match get(ENV_DIM) {
            Some(value) if !value.trim().is_empty() => {
                let dim: usize = value.trim().parse().map_err(|_| {
                    MyError::String(format!("{ENV_DIM} must be a positive integer"))
                })?;
                if dim == 0 {
                    return Err(MyError::String(format!(
                        "{ENV_DIM} must be a positive integer"
                    )));
                }
                Some(dim)
            }
            _ => None,
        };
        let batch = match get(ENV_BATCH) {
            Some(value) if !value.trim().is_empty() => value
                .trim()
                .parse()
                .map_err(|_| MyError::String(format!("{ENV_BATCH} must be a positive integer")))?,
            _ => DEFAULT_BATCH,
        };
        if batch == 0 {
            return Err(MyError::String(format!(
                "{ENV_BATCH} must be a positive integer"
            )));
        }

        Ok(Self {
            kind,
            url,
            model,
            api_key,
            dim,
            batch,
        })
    }

    pub fn from_env() -> Result<Self> {
        Self::from_vars(|name| std::env::var(name).ok())
    }

    /// Stable identity used to invalidate stored vectors. The model name and
    /// host identify the vector space; a different provider or model yields a
    /// different id and therefore a one-off full rebuild.
    pub fn model_id(&self) -> String {
        if self.kind == ProviderKind::Onnx {
            return ONNX_MODEL_ID.to_string();
        }
        let host = self
            .url
            .split_once("://")
            .map(|(_, rest)| rest)
            .unwrap_or(&self.url)
            .split('/')
            .next()
            .unwrap_or(&self.url);
        format!("{}@{}", self.model, host)
    }

    /// Construct the embedder for the configured provider.
    pub fn embedder(&self, db_file: &Path) -> Result<Box<dyn Embedder>> {
        #[cfg(feature = "semantic")]
        if self.kind == ProviderKind::Onnx {
            return Ok(Box::new(OnnxEmbedder::load(db_file)?));
        }
        #[cfg(not(feature = "semantic"))]
        if self.kind == ProviderKind::Onnx {
            let _ = db_file;
            return Err(MyError::String(
                "built without the semantic feature".to_string(),
            ));
        }
        let client = Box::new(UreqClient::new()?);
        Ok(Box::new(HttpEmbedder::new(self, client)?))
    }
}

/// Dimension of models served by OpenCode Go and other common endpoints.
/// Unknown models are probed once instead of guessing.
pub(crate) fn known_dim(model: &str) -> Option<usize> {
    match model {
        "text-embedding-3-small" | "codestral-embed" => Some(1536),
        "text-embedding-3-large" | "gemini-embedding-001" | "gemini-embedding-2" => Some(3072),
        "qwen3-embedding-8b" => Some(4096),
        "mistral-embed" => Some(1024),
        _ => None,
    }
}

/// Minimal transport seam: production uses ureq, tests use a stub so no
/// network access is needed to exercise batching, retries and vector parsing.
pub trait HttpClient {
    fn post(&self, url: &str, api_key: &str, body: &str) -> Result<(u16, String)>;
}

pub struct UreqClient {
    agent: ureq::Agent,
}

impl UreqClient {
    pub fn new() -> Result<Self> {
        let config = ureq::Agent::config_builder()
            // Keep error bodies so an API error can report the server's message.
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(REQUEST_TIMEOUT_SECS)))
            .build();
        Ok(Self {
            agent: ureq::Agent::new_with_config(config),
        })
    }
}

impl HttpClient for UreqClient {
    fn post(&self, url: &str, api_key: &str, body: &str) -> Result<(u16, String)> {
        let mut request = self
            .agent
            .post(url)
            .header("content-type", "application/json")
            .header("user-agent", "mesh.nvim/1.0");
        if !api_key.is_empty() {
            request = request.header("authorization", &format!("Bearer {api_key}"));
        }
        let mut response = request
            .send(body)
            .map_err(|error| MyError::String(format!("embedding request failed: {error}")))?;
        let status = response.status().as_u16();
        let text = response
            .body_mut()
            .read_to_string()
            .map_err(|error| MyError::String(format!("embedding response read failed: {error}")))?;
        Ok((status, text))
    }
}

pub struct HttpEmbedder {
    client: Box<dyn HttpClient>,
    url: String,
    model: String,
    api_key: String,
    id: String,
    dim: usize,
    batch: usize,
}

impl HttpEmbedder {
    pub fn new(config: &EmbedConfig, client: Box<dyn HttpClient>) -> Result<Self> {
        let dim = config.dim.or_else(|| known_dim(&config.model)).unwrap_or(0);
        let mut embedder = Self {
            client,
            url: config.url.clone(),
            model: config.model.clone(),
            api_key: config.api_key.clone(),
            id: config.model_id(),
            dim,
            batch: config.batch.max(1),
        };
        if embedder.dim == 0 {
            // An unknown model still needs a dimension for `embedding_state`.
            // One tiny request is cheaper than embedding the whole vault with
            // a wrong dimension (which silently yields cosine 0 on reads).
            let probe = embedder.request(&["dimension probe".to_string()])?;
            let found = probe.first().map(Vec::len).unwrap_or(0);
            if found == 0 {
                return Err(MyError::String(
                    "embedding endpoint returned no vectors for the dimension probe".to_string(),
                ));
            }
            embedder.dim = found;
        }
        Ok(embedder)
    }

    fn request(&self, texts: &[String]) -> Result<Vec<Vec<f32>>> {
        let body = request_body(&self.model, texts);
        let mut status = 0;
        let mut text = String::new();
        for attempt in 0..RETRY_ATTEMPTS {
            let (code, response) = self.client.post(&self.url, &self.api_key, &body)?;
            status = code;
            text = response;
            if (code == 429 || code >= 500) && attempt + 1 < RETRY_ATTEMPTS {
                thread::sleep(Duration::from_millis(100 * (attempt as u64 + 1)));
                continue;
            }
            break;
        }
        if !(200..300).contains(&status) {
            return Err(http_error(status, &text));
        }
        let vectors = parse_embeddings(&text)?;
        if vectors.len() != texts.len() {
            return Err(MyError::String(format!(
                "embedding endpoint returned {} vectors for {} inputs",
                vectors.len(),
                texts.len()
            )));
        }
        if self.dim > 0 {
            for vector in &vectors {
                if vector.len() != self.dim {
                    return Err(MyError::String(format!(
                        "embedding endpoint returned a {}-dimensional vector; expected {} for '{}'",
                        vector.len(),
                        self.dim,
                        self.model
                    )));
                }
            }
        }
        Ok(vectors)
    }
}

impl Embedder for HttpEmbedder {
    fn model_id(&self) -> &str {
        &self.id
    }

    fn dim(&self) -> usize {
        self.dim
    }

    fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f32>>> {
        let mut vectors = Vec::with_capacity(texts.len());
        for chunk in texts.chunks(self.batch.max(1)) {
            vectors.extend(self.request(chunk)?);
        }
        Ok(vectors)
    }
}

pub(crate) fn request_body(model: &str, texts: &[String]) -> String {
    let input: Vec<&str> = texts.iter().map(String::as_str).collect();
    serde_json::json!({ "model": model, "input": input }).to_string()
}

fn error_message(value: &Value) -> Option<String> {
    match value.get("error") {
        Some(Value::String(message)) => Some(message.clone()),
        Some(Value::Object(error)) => error
            .get("message")
            .and_then(Value::as_str)
            .or_else(|| error.get("type").and_then(Value::as_str))
            .map(str::to_string),
        _ => None,
    }
}

fn http_error(status: u16, body: &str) -> MyError {
    let detail = serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|value| error_message(&value))
        .unwrap_or_else(|| body.trim().chars().take(200).collect());
    MyError::String(format!(
        "embedding endpoint returned HTTP {status}: {detail}"
    ))
}

pub(crate) fn parse_embeddings(body: &str) -> Result<Vec<Vec<f32>>> {
    let value: Value = serde_json::from_str(body)
        .map_err(|error| MyError::String(format!("invalid embedding response: {error}")))?;
    if let Some(message) = error_message(&value) {
        return Err(MyError::String(format!(
            "embedding endpoint error: {message}"
        )));
    }
    let data = value
        .get("data")
        .and_then(Value::as_array)
        .ok_or_else(|| MyError::String("embedding response has no 'data' array".to_string()))?;
    let mut indexed: Vec<(usize, Vec<f32>)> = Vec::with_capacity(data.len());
    for (position, item) in data.iter().enumerate() {
        let index = item
            .get("index")
            .and_then(Value::as_u64)
            .unwrap_or(position as u64) as usize;
        let vector =
            item.get("embedding")
                .and_then(Value::as_array)
                .ok_or_else(|| MyError::String("embedding item has no vector".to_string()))?
                .iter()
                .map(|number| {
                    number.as_f64().map(|value| value as f32).ok_or_else(|| {
                        MyError::String("embedding vector is not numeric".to_string())
                    })
                })
                .collect::<Result<Vec<f32>>>()?;
        indexed.push((index, vector));
    }
    indexed.sort_by_key(|(index, _)| *index);
    Ok(indexed.into_iter().map(|(_, vector)| vector).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;
    use crate::embed_index::update_embeddings;
    use std::collections::{HashMap, VecDeque};
    use std::fs;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    fn vars(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let map: HashMap<String, String> = pairs
            .iter()
            .map(|(key, value)| ((*key).to_string(), (*value).to_string()))
            .collect();
        move |name| map.get(name).cloned()
    }

    fn stub_config(model: &str, dim: usize) -> EmbedConfig {
        EmbedConfig {
            kind: ProviderKind::OpenAi,
            url: "https://example.test/v1/embeddings".to_string(),
            model: model.to_string(),
            api_key: "secret".to_string(),
            dim: Some(dim),
            batch: 4,
        }
    }

    /// Responds with one vector per input; records every request body.
    struct StubClient {
        calls: Arc<Mutex<Vec<String>>>,
        responses: Mutex<VecDeque<(u16, String)>>,
    }

    impl StubClient {
        fn constant(calls: Arc<Mutex<Vec<String>>>) -> Self {
            Self {
                calls,
                responses: Mutex::new(VecDeque::new()),
            }
        }

        fn sequence(responses: Vec<(u16, String)>) -> Self {
            Self {
                calls: Arc::new(Mutex::new(Vec::new())),
                responses: Mutex::new(responses.into()),
            }
        }
    }

    impl HttpClient for StubClient {
        fn post(&self, _url: &str, _api_key: &str, body: &str) -> Result<(u16, String)> {
            self.calls.lock().unwrap().push(body.to_string());
            if let Some((status, text)) = self.responses.lock().unwrap().pop_front() {
                return Ok((status, text));
            }
            let count = serde_json::from_str::<Value>(body)
                .ok()
                .and_then(|value| value.get("input").and_then(Value::as_array).map(Vec::len))
                .unwrap_or(1);
            let data: Vec<Value> = (0..count)
                .map(|index| {
                    serde_json::json!({
                        "index": index,
                        "embedding": [0.0, 1.0, 0.0, 0.0],
                    })
                })
                .collect();
            Ok((200, serde_json::json!({ "data": data }).to_string()))
        }
    }

    fn response(count: usize) -> String {
        let data: Vec<Value> = (0..count)
            .map(|index| {
                serde_json::json!({
                    "index": index,
                    "embedding": [0.0, 1.0, 0.0, 0.0],
                })
            })
            .collect();
        serde_json::json!({ "data": data }).to_string()
    }

    fn temp_vault() -> (std::path::PathBuf, std::path::PathBuf) {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let base = std::env::temp_dir().join(format!(
            "mesh-provider-test-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        let notes = base.join("notes");
        fs::create_dir_all(&notes).unwrap();
        fs::create_dir_all(base.join("db")).unwrap();
        (notes, base.join("db").join("vault.duckdb"))
    }

    #[test]
    fn local_onnx_is_the_default() {
        let config = EmbedConfig::from_vars(vars(&[])).unwrap();
        assert_eq!(config.kind, ProviderKind::Onnx);
        assert_eq!(config.model_id(), ONNX_MODEL_ID);
    }

    #[test]
    fn opencode_go_preset_uses_the_go_endpoint_and_key_env() {
        let config = EmbedConfig::from_vars(vars(&[
            (ENV_PROVIDER, "opencode-go"),
            (DEFAULT_KEY_ENV, "test-key"),
        ]))
        .unwrap();
        assert_eq!(config.url, OPENCODE_GO_URL);
        assert_eq!(config.model, DEFAULT_MODEL);
        assert_eq!(config.api_key, "test-key");
        assert_eq!(config.dim, None); // resolved when the embedder is built
        assert_eq!(known_dim(&config.model), Some(1536));
        assert_eq!(config.model_id(), "text-embedding-3-small@opencode.ai");

        let missing = EmbedConfig::from_vars(vars(&[(ENV_PROVIDER, "opencode-go")]));
        assert!(missing.unwrap_err().to_string().contains(DEFAULT_KEY_ENV));
    }

    #[test]
    fn generic_provider_requires_a_url_and_rejects_unknown_kinds() {
        let no_url = EmbedConfig::from_vars(vars(&[(ENV_PROVIDER, "openai")]));
        assert!(no_url.unwrap_err().to_string().contains(ENV_URL));

        let unknown = EmbedConfig::from_vars(vars(&[(ENV_PROVIDER, " mystery ")]));
        assert!(unknown.unwrap_err().to_string().contains("unknown"));
    }

    #[test]
    fn explicit_dimension_and_batch_are_parsed() {
        let config = EmbedConfig::from_vars(vars(&[
            (ENV_PROVIDER, "openai"),
            (ENV_URL, "http://localhost:11434/v1/embeddings"),
            (ENV_MODEL, "nomic-embed-text"),
            (ENV_DIM, "768"),
            (ENV_BATCH, "8"),
        ]))
        .unwrap();
        assert_eq!(config.dim, Some(768));
        assert_eq!(config.batch, 8);
        assert!(config.api_key.is_empty()); // local endpoints need no key
    }

    #[test]
    fn request_body_escapes_text() {
        let body = request_body("m", &["a \"quote\"\nand a tab\t".to_string()]);
        let value: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(value["model"], "m");
        assert_eq!(value["input"][0], "a \"quote\"\nand a tab\t");
    }

    #[test]
    fn response_parsing_orders_by_index_and_reports_api_errors() {
        let body = r#"{"data":[
            {"index":1,"embedding":[0.5,0.25]},
            {"index":0,"embedding":[1.0,2.0]}
        ]}"#;
        assert_eq!(
            parse_embeddings(body).unwrap(),
            vec![vec![1.0, 2.0], vec![0.5, 0.25]]
        );
        let error = parse_embeddings(r#"{"error":{"message":"bad model"}}"#).unwrap_err();
        assert!(error.to_string().contains("bad model"));
    }

    #[test]
    fn rate_limits_are_retried() {
        let client = StubClient::sequence(vec![
            (429, r#"{"error":{"message":"slow down"}}"#.to_string()),
            (200, response(1)),
        ]);
        let config = stub_config("retry-model", 4);
        let embedder = HttpEmbedder::new(&config, Box::new(client)).unwrap();
        let vectors = embedder.embed(&["hello".to_string()]).unwrap();
        assert_eq!(vectors.len(), 1);
    }

    #[test]
    fn wrong_dimension_is_an_error_not_a_silent_zero_score() {
        let client = StubClient::constant(Arc::new(Mutex::new(Vec::new())));
        let config = stub_config("wrong-dim", 3);
        let embedder = HttpEmbedder::new(&config, Box::new(client)).unwrap();
        let error = embedder.embed(&["hello".to_string()]).unwrap_err();
        assert!(error.to_string().contains("expected 3"));
    }

    #[test]
    fn switching_provider_rebuilds_once_then_refreshes_incrementally() {
        let (notes, db_file) = temp_vault();
        fs::write(
            notes.join("alpha.md"),
            "---\nid: Alpha\naliases: Alpha\ntype: note\ntags: []\n---\n# Alpha\nalpha text\n",
        )
        .unwrap();
        Db::init(&notes, &db_file).unwrap().process_files().unwrap();

        let calls = Arc::new(Mutex::new(Vec::new()));
        let first = HttpEmbedder::new(
            &stub_config("model-a", 4),
            Box::new(StubClient::constant(Arc::clone(&calls))),
        )
        .unwrap();
        let report = update_embeddings(&first, &notes, &db_file, &mut |_, _| {}).unwrap();
        assert!(report.embedded > 0);
        assert!(!report.cleared);
        let before = calls.lock().unwrap().len();

        let second = update_embeddings(&first, &notes, &db_file, &mut |_, _| {}).unwrap();
        assert_eq!(second.embedded, 0);
        assert_eq!(calls.lock().unwrap().len(), before);

        let switched = HttpEmbedder::new(
            &stub_config("model-b", 4),
            Box::new(StubClient::constant(Arc::clone(&calls))),
        )
        .unwrap();
        let report = update_embeddings(&switched, &notes, &db_file, &mut |_, _| {}).unwrap();
        assert!(report.cleared && report.embedded > 0);
    }
}
