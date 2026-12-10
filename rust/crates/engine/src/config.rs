//! Configuration, all from the environment. No address, key or path is built in: this crate is
//! public, the services it talks to are not.
//!
//! Two variables are optional: a deployment that keeps its keys in the environment leaves both
//! unset and never touches a database.
//!
//! - `PILOT_DATABASE_URL` (optional): Postgres that holds tenants and API keys, so a superadmin can
//!   manage keys without editing env files. Unset, only the `PILOT_CLIENT_KEYS` keys work and no
//!   database is touched. Set, the engine applies its own migrations (`crates/engine/migrations`)
//!   and accepts stored keys as well.
//! - `PILOT_ADMIN_KEY` (optional, at least 32 bytes): the bearer key another service sends to
//!   `/admin/v1` to create tenants and keys. Unset, those routes are not mounted.

use std::collections::HashMap;
use std::fmt;
use std::path::PathBuf;
use std::time::Duration;

use crate::keys::{Capability, Grant};

#[derive(Clone)]
pub struct Config {
    /// Where this service listens, e.g. `127.0.0.1:18095`.
    pub addr: String,
    /// The URL belajar-server reaches this service at; page links are built on it.
    pub public_url: String,
    /// The knowledge base (rantai-kb), e.g. `http://kb:8080`.
    pub kb_url: String,
    /// Its read-only key, read from a file so it never sits in a unit file or a shell history.
    pub kb_key: String,
    /// An OpenAI-compatible chat endpoint base, e.g. `http://llm:8000` (`/v1/chat/completions`).
    pub llm_url: String,
    /// The model name to send; llama-server ignores it.
    pub llm_model: String,
    /// A llama-server `--reranking` endpoint base (`/v1/rerank`). Without one, the knowledge
    /// base's own rerank order is used.
    pub rerank_url: Option<String>,
    /// Bearer keys belajar-server sends, each tied to a grade: `7.ask=<key>,7.learn=<key>,...`.
    pub client_keys: HashMap<String, Grant>,
    /// Postgres that holds tenants and API keys. `None` keeps the engine environment-key only.
    pub database_url: Option<String>,
    /// Server-to-server bearer key for `/admin/v1`. `None` leaves those routes unmounted.
    pub admin_key: Option<String>,
    /// Signs the book and figure links, so only a learner holding one can fetch a file.
    pub url_secret: String,
    /// Where original books are cached after the first download.
    pub cache_dir: PathBuf,
    /// Per request to the knowledge base, the reranker or the first token of the model.
    pub timeout: Duration,
}

/// Printed on startup and in errors: never the keys or the signing secret.
impl fmt::Debug for Config {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Config")
            .field("addr", &self.addr)
            .field("public_url", &self.public_url)
            .field("kb_url", &self.kb_url)
            .field("kb_key", &"[redacted]")
            .field("llm_url", &self.llm_url)
            .field("llm_model", &self.llm_model)
            .field("rerank_url", &self.rerank_url)
            .field(
                "client_keys",
                &format!("[{} redacted]", self.client_keys.len()),
            )
            .field("database_url", &self.database_url.as_ref().map(|_| "[set]"))
            .field("admin_key", &self.admin_key.as_ref().map(|_| "[redacted]"))
            .field("url_secret", &"[redacted]")
            .field("cache_dir", &self.cache_dir)
            .field("timeout", &self.timeout)
            .finish()
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("{0} is required and is not set")]
    Missing(&'static str),
    #[error("{name} is not valid: {reason}")]
    Invalid { name: &'static str, reason: String },
}

fn required(name: &'static str) -> Result<String, ConfigError> {
    std::env::var(name)
        .ok()
        .filter(|v| !v.trim().is_empty())
        .ok_or(ConfigError::Missing(name))
}

fn optional(name: &'static str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.trim().is_empty())
}

/// `7.ask=k1, 10.practice=k2` -> {k1: grade 7 ask, k2: grade 10 practice}. The assistant part is
/// the key's capability: an ask key cannot generate practice sets.
pub fn parse_client_keys(raw: &str) -> Result<HashMap<String, Grant>, String> {
    let mut keys = HashMap::new();
    for (index, entry) in raw.split(',').enumerate() {
        let entry = entry.trim();
        if entry.is_empty() {
            continue;
        }
        let (left, key) = entry
            .split_once('=')
            .ok_or_else(|| format!("entry {index} has no '='"))?;
        let (grade, assistant) = left
            .trim()
            .split_once('.')
            .ok_or_else(|| format!("entry {index} is not <grade>.<assistant>=<key>"))?;
        let grade = grade
            .parse::<u8>()
            .ok()
            .filter(|g| (1..=12).contains(g))
            .ok_or_else(|| format!("entry {index} does not start with a grade 1-12"))?;
        let capability = Capability::parse(assistant.trim())
            .ok_or_else(|| format!("entry {index} names no assistant: ask, learn or practice"))?;
        let key = key.trim();
        if key.is_empty() {
            return Err(format!("entry {index} has an empty key"));
        }
        keys.insert(key.to_owned(), Grant { grade, capability });
    }
    if keys.is_empty() {
        return Err("no keys".into());
    }
    Ok(keys)
}

/// `PILOT_URL_SECRET`: long enough that guessing it is not the cheapest way into the books.
fn parse_url_secret(raw: &str) -> Result<String, ConfigError> {
    let secret = raw.trim();
    if secret.len() < 32 {
        return Err(ConfigError::Invalid {
            name: "PILOT_URL_SECRET",
            reason: "it must be at least 32 bytes".into(),
        });
    }
    Ok(secret.to_owned())
}

/// `PILOT_ADMIN_KEY`: the same bar as the signing secret, since it mints every tenant's key.
fn parse_admin_key(raw: &str) -> Result<String, ConfigError> {
    let key = raw.trim();
    if key.len() < 32 {
        return Err(ConfigError::Invalid {
            name: "PILOT_ADMIN_KEY",
            reason: "it must be at least 32 bytes".into(),
        });
    }
    Ok(key.to_owned())
}

impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        let key_file = required("PILOT_KB_KEY_FILE")?;
        let kb_key = std::fs::read_to_string(&key_file)
            .map_err(|e| ConfigError::Invalid {
                name: "PILOT_KB_KEY_FILE",
                reason: format!("cannot read it: {e}"),
            })?
            .trim()
            .to_owned();
        if kb_key.is_empty() {
            return Err(ConfigError::Invalid {
                name: "PILOT_KB_KEY_FILE",
                reason: "the file is empty".into(),
            });
        }
        let client_keys = parse_client_keys(&required("PILOT_CLIENT_KEYS")?).map_err(|reason| {
            ConfigError::Invalid {
                name: "PILOT_CLIENT_KEYS",
                reason,
            }
        })?;
        let timeout_s = optional("PILOT_TIMEOUT_S")
            .map(|v| {
                v.parse::<u64>().map_err(|e| ConfigError::Invalid {
                    name: "PILOT_TIMEOUT_S",
                    reason: e.to_string(),
                })
            })
            .transpose()?
            .unwrap_or(120);
        let addr = optional("PILOT_ADDR").unwrap_or_else(|| "127.0.0.1:18095".into());
        let public_url = optional("PILOT_PUBLIC_URL").unwrap_or_else(|| format!("http://{addr}"));
        let url_secret = parse_url_secret(&required("PILOT_URL_SECRET")?)?;
        let admin_key = optional("PILOT_ADMIN_KEY")
            .map(|raw| parse_admin_key(&raw))
            .transpose()?;
        Ok(Self {
            addr,
            public_url: public_url.trim_end_matches('/').to_owned(),
            kb_url: required("PILOT_KB_URL")?.trim_end_matches('/').to_owned(),
            kb_key,
            llm_url: required("PILOT_LLM_URL")?.trim_end_matches('/').to_owned(),
            llm_model: optional("PILOT_LLM_MODEL").unwrap_or_else(|| "base".into()),
            rerank_url: optional("PILOT_RERANK_URL").map(|u| u.trim_end_matches('/').to_owned()),
            client_keys,
            database_url: optional("PILOT_DATABASE_URL"),
            admin_key,
            url_secret,
            cache_dir: PathBuf::from(
                optional("PILOT_CACHE_DIR").unwrap_or_else(|| "pilot-cache".into()),
            ),
            timeout: Duration::from_secs(timeout_s),
        })
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "tests")]

    use super::*;

    #[test]
    fn keys_map_to_their_grade_and_assistant() {
        let keys = parse_client_keys("7.ask=a7, 7.learn = l7 ,10.practice=p10").unwrap();
        let grant = |grade, capability| Some(Grant { grade, capability });
        assert_eq!(keys.get("a7").copied(), grant(7, Capability::Ask));
        assert_eq!(keys.get("l7").copied(), grant(7, Capability::Learn));
        assert_eq!(keys.get("p10").copied(), grant(10, Capability::Practice));
    }

    #[test]
    fn a_bad_entry_is_refused() {
        assert!(parse_client_keys("").is_err());
        assert!(parse_client_keys("7.ask").is_err());
        assert!(parse_client_keys("13.ask=x").is_err());
        assert!(parse_client_keys("x.ask=y").is_err());
        assert!(parse_client_keys("7.ask=").is_err());
        assert!(parse_client_keys("7=x").is_err());
        assert!(parse_client_keys("7.admin=x").is_err());
    }

    #[test]
    fn the_signing_secret_must_be_at_least_32_bytes() {
        assert!(parse_url_secret("too-short").is_err());
        assert!(parse_url_secret("").is_err());
        let secret = "0123456789abcdef0123456789abcdef";
        assert_eq!(parse_url_secret(secret).unwrap(), secret);
    }

    #[test]
    fn debug_never_prints_a_key_or_the_signing_secret() {
        let config = Config {
            addr: "127.0.0.1:0".into(),
            public_url: "http://127.0.0.1:0".into(),
            kb_url: "http://127.0.0.1:1".into(),
            kb_key: "kb-secret".into(),
            llm_url: "http://127.0.0.1:2".into(),
            llm_model: "base".into(),
            rerank_url: None,
            client_keys: HashMap::from([(
                "client-secret".to_owned(),
                Grant {
                    grade: 7,
                    capability: Capability::Ask,
                },
            )]),
            database_url: Some("postgres://user:db-password@127.0.0.1/db".into()),
            admin_key: Some("admin-secret-admin-secret-0001".into()),
            url_secret: "signing-secret-signing-secret-01".into(),
            cache_dir: PathBuf::from("/tmp/cache"),
            timeout: Duration::from_secs(5),
        };
        let printed = format!("{config:?}");
        assert!(!printed.contains("kb-secret"));
        assert!(!printed.contains("client-secret"));
        assert!(!printed.contains("signing-secret"));
        assert!(!printed.contains("admin-secret"));
        assert!(!printed.contains("db-password"));
    }

    #[test]
    fn the_admin_key_must_be_at_least_32_bytes_and_may_be_absent() {
        assert!(parse_admin_key("too-short").is_err());
        assert!(parse_admin_key("").is_err());
        let key = "0123456789abcdef0123456789abcdef";
        assert_eq!(parse_admin_key(key).unwrap(), key);
    }
}
