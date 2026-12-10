//! The engine's optional Postgres: tenants and API keys, and the cache in front of the lookup that
//! every request makes. Without a database none of this is built and only `PILOT_CLIENT_KEYS` count.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use chrono::{DateTime, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use crate::keys::{self, Capability, Grant};

/// How long a resolved key is trusted without asking the database again. A revoke done by another
/// instance of the engine lands within this window; a revoke on this instance clears the entry.
const DEFAULT_CACHE_TTL: Duration = Duration::from_secs(30);

/// `last_used_at` is written at most once per key per this period.
const LAST_USED_INTERVAL: Duration = Duration::from_secs(60);

/// How long a pool may take to hand out a connection before its key lookup fails. The engine is on
/// a request path, so a database that is gone must fail a request quickly, not hold it.
const ACQUIRE_TIMEOUT: Duration = Duration::from_secs(2);

/// After a failed lookup, the pool is not asked again for this long. Without it every stored-key
/// request during an outage would wait out [`ACQUIRE_TIMEOUT`].
const FAILURE_BACKOFF: Duration = Duration::from_secs(5);

/// A `SELECT` of one key row joined to its tenant, completed by the macro's argument.
macro_rules! key_select {
    ($tail:literal) => {
        concat!(
            "SELECT k.id, t.slug AS tenant_slug, k.label, k.key_prefix, k.grade, k.capability, \
             k.created_at, k.revoked_at, k.last_used_at, k.key_hash FROM api_keys k \
             JOIN tenants t ON t.id = k.tenant_id ",
            $tail
        )
    };
}

/// A key row, without the hash that matched it. Timestamps are formatted by the admin API.
#[derive(Debug, Clone)]
pub struct StoredKey {
    pub id: Uuid,
    pub tenant_slug: String,
    pub label: String,
    pub key_prefix: String,
    pub grade: u8,
    pub capability: Capability,
    pub created_at: DateTime<Utc>,
    pub revoked_at: Option<DateTime<Utc>>,
    pub last_used_at: Option<DateTime<Utc>>,
    /// Only so a revoke can clear the cache entry. Never serialized.
    hash: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct Tenant {
    pub id: Uuid,
    pub slug: String,
    pub name: String,
    pub created_at: DateTime<Utc>,
}

/// A newly issued key: the record, and the one moment the plaintext exists outside the caller.
pub struct IssuedKey {
    pub record: StoredKey,
    pub plaintext: String,
}

#[derive(Debug, Clone)]
struct Cached {
    id: Uuid,
    resolved: Grant,
    at: Instant,
}

/// One Postgres pool and the per-key cache. Not `Clone`: the pool is cheap to clone, but the cache
/// is meant to be shared, so callers hold it behind the `App`'s `Arc`.
pub struct KeyStore {
    pool: PgPool,
    cache: tokio::sync::RwLock<HashMap<Vec<u8>, Cached>>,
    cache_ttl: Duration,
    last_used: Mutex<HashMap<Uuid, Instant>>,
    unreachable_since: Mutex<Option<Instant>>,
}

#[derive(sqlx::FromRow)]
struct KeyRow {
    id: Uuid,
    tenant_slug: String,
    label: String,
    key_prefix: String,
    grade: i16,
    capability: String,
    created_at: DateTime<Utc>,
    revoked_at: Option<DateTime<Utc>>,
    last_used_at: Option<DateTime<Utc>>,
    key_hash: Vec<u8>,
}

impl KeyRow {
    /// `None` for a row the schema's checks should have made impossible: the caller refuses the key
    /// rather than guess a grade.
    fn into_stored(self) -> Option<StoredKey> {
        let grade = u8::try_from(self.grade)
            .ok()
            .filter(|g| (1..=12).contains(g))?;
        let capability = Capability::parse(&self.capability)?;
        Some(StoredKey {
            id: self.id,
            tenant_slug: self.tenant_slug,
            label: self.label,
            key_prefix: self.key_prefix,
            grade,
            capability,
            created_at: self.created_at,
            revoked_at: self.revoked_at,
            last_used_at: self.last_used_at,
            hash: self.key_hash,
        })
    }
}

#[derive(sqlx::FromRow)]
struct TenantRow {
    id: Uuid,
    slug: String,
    name: String,
    created_at: DateTime<Utc>,
}

impl From<TenantRow> for Tenant {
    fn from(row: TenantRow) -> Self {
        Self {
            id: row.id,
            slug: row.slug,
            name: row.name,
            created_at: row.created_at,
        }
    }
}

impl KeyStore {
    /// Parses the URL without connecting: the process starts even when Postgres is down, and a
    /// query then fails and is logged. Environment keys keep working either way.
    pub fn connect(url: &str) -> Result<Self, String> {
        let pool = sqlx::postgres::PgPoolOptions::new()
            .acquire_timeout(ACQUIRE_TIMEOUT)
            .connect_lazy(url)
            .map_err(|e| e.to_string())?;
        Ok(Self::from_pool(pool))
    }

    /// Whether the database answers a trivial query within `timeout`, for `/health/ready`.
    pub async fn healthy(&self, timeout: Duration) -> bool {
        let ping = sqlx::query_scalar::<_, i32>("SELECT 1").fetch_one(&self.pool);
        matches!(tokio::time::timeout(timeout, ping).await, Ok(Ok(1)))
    }

    /// Wraps a pool someone else owns (a `#[sqlx::test]` database).
    #[must_use]
    pub fn from_pool(pool: PgPool) -> Self {
        Self {
            pool,
            cache: tokio::sync::RwLock::new(HashMap::new()),
            cache_ttl: DEFAULT_CACHE_TTL,
            last_used: Mutex::new(HashMap::new()),
            unreachable_since: Mutex::new(None),
        }
    }

    /// Shortens (or lengthens) how long a resolved key is cached. Tests use milliseconds.
    #[must_use]
    pub fn with_cache_ttl(mut self, ttl: Duration) -> Self {
        self.cache_ttl = ttl;
        self
    }

    /// Applies `crates/engine/migrations`. The engine owns this database, so these are separate
    /// from the server's migrations.
    pub async fn migrate(&self) -> Result<(), sqlx::migrate::MigrateError> {
        // A bare `migrations` is refused by `sqlx::migrate!` as relative to the source file; the
        // `./` form is resolved against this crate's manifest directory.
        sqlx::migrate!("./migrations").run(&self.pool).await
    }

    /// A key, or `None` when it is unknown or revoked. Neither is cached beyond the current
    /// request, so a newly created key works at once. An error means the database could not be
    /// asked; the caller refuses the key and logs it.
    pub async fn resolve(&self, plaintext: &str) -> Result<Option<Grant>, String> {
        let hash = keys::hash_key(plaintext);
        if let Some(cached) = self.cached(&hash).await {
            self.note_use(cached.id);
            return Ok(Some(cached.resolved));
        }
        if self.recently_unreachable() {
            return Err("the api key database was unreachable a moment ago".to_owned());
        }
        let row = sqlx::query_as::<_, KeyRow>(key_select!(
            "WHERE k.key_hash = $1 AND k.revoked_at IS NULL"
        ))
        .bind(&hash)
        .fetch_optional(&self.pool)
        .await
        .map_err(|error| {
            self.mark_unreachable();
            error.to_string()
        })?;
        self.mark_reachable();
        let Some(row) = row else {
            return Ok(None);
        };
        let Some(stored) = row.into_stored() else {
            tracing::warn!(
                "an api key row has a grade or capability the schema does not allow; refusing it"
            );
            return Ok(None);
        };
        let resolved = Grant {
            grade: stored.grade,
            capability: stored.capability,
        };
        self.cache.write().await.insert(
            hash,
            Cached {
                id: stored.id,
                resolved,
                at: Instant::now(),
            },
        );
        self.note_use(stored.id);
        Ok(Some(resolved))
    }

    async fn cached(&self, hash: &[u8]) -> Option<Cached> {
        let cache = self.cache.read().await;
        let entry = cache.get(hash)?;
        (entry.at.elapsed() < self.cache_ttl).then(|| entry.clone())
    }

    /// Whether the last lookup failed so recently that asking again would only wait.
    fn recently_unreachable(&self) -> bool {
        self.unreachable_since
            .lock()
            .ok()
            .and_then(|since| *since)
            .is_some_and(|since| since.elapsed() < FAILURE_BACKOFF)
    }

    fn mark_unreachable(&self) {
        if let Ok(mut since) = self.unreachable_since.lock() {
            *since = Some(Instant::now());
        }
    }

    fn mark_reachable(&self) {
        if let Ok(mut since) = self.unreachable_since.lock() {
            *since = None;
        }
    }

    /// Records the use now and writes it later, so no request waits on the write. A key used in a
    /// burst is written once per [`LAST_USED_INTERVAL`], not once per request.
    fn note_use(&self, id: Uuid) {
        let now = Instant::now();
        // A poisoned lock means another thread panicked while holding it; losing the timestamp is
        // better than failing the request.
        let Ok(mut last_used) = self.last_used.lock() else {
            return;
        };
        if !should_touch(last_used.get(&id).copied(), now, LAST_USED_INTERVAL) {
            return;
        }
        last_used.insert(id, now);
        drop(last_used);
        let pool = self.pool.clone();
        tokio::spawn(async move {
            let result = sqlx::query("UPDATE api_keys SET last_used_at = now() WHERE id = $1")
                .bind(id)
                .execute(&pool)
                .await;
            if let Err(error) = result {
                tracing::warn!(%error, "cannot record when an api key was last used");
            }
        });
    }

    pub async fn tenant_exists(&self, slug: &str) -> Result<bool, sqlx::Error> {
        sqlx::query_scalar::<_, bool>("SELECT EXISTS(SELECT 1 FROM tenants WHERE slug = $1)")
            .bind(slug)
            .fetch_one(&self.pool)
            .await
    }

    pub async fn list_tenants(&self) -> Result<Vec<Tenant>, sqlx::Error> {
        let rows = sqlx::query_as::<_, TenantRow>(
            "SELECT id, slug, name, created_at FROM tenants ORDER BY id",
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.into_iter().map(Tenant::from).collect())
    }

    /// A duplicate slug comes back as [`is_unique_violation`], which the admin API turns into 409.
    pub async fn create_tenant(&self, slug: &str, name: &str) -> Result<Tenant, sqlx::Error> {
        sqlx::query_as::<_, TenantRow>(
            "INSERT INTO tenants (id, slug, name) VALUES ($1, $2, $3) \
             RETURNING id, slug, name, created_at",
        )
        .bind(Uuid::now_v7())
        .bind(slug)
        .bind(name)
        .fetch_one(&self.pool)
        .await
        .map(Tenant::from)
    }

    /// Newest first, within a tenant or across all of them. The cursor is the id of the last row of
    /// the previous page, so the order has to be stable; UUIDv7 gives that.
    pub async fn list_keys(
        &self,
        tenant: Option<&str>,
        cursor: Option<Uuid>,
        limit: i64,
    ) -> Result<(Vec<StoredKey>, Option<Uuid>), sqlx::Error> {
        let rows = sqlx::query_as::<_, KeyRow>(key_select!(
            "WHERE ($1::text IS NULL OR t.slug = $1) AND ($2::uuid IS NULL OR k.id < $2) \
             ORDER BY k.id DESC LIMIT $3"
        ))
        .bind(tenant)
        .bind(cursor)
        // One extra row tells us whether there is another page without a second query.
        .bind(limit.saturating_add(1))
        .fetch_all(&self.pool)
        .await?;
        let has_more = i64::try_from(rows.len()).unwrap_or(i64::MAX) > limit;
        let mut keys: Vec<StoredKey> = rows.into_iter().filter_map(KeyRow::into_stored).collect();
        keys.truncate(usize::try_from(limit).unwrap_or(usize::MAX));
        let next = if has_more {
            keys.last().map(|k| k.id)
        } else {
            None
        };
        Ok((keys, next))
    }

    /// Issues a key for the tenant, or `None` when no tenant has that slug. The plaintext exists
    /// only in the returned [`IssuedKey`].
    pub async fn create_key(
        &self,
        tenant_slug: &str,
        label: &str,
        grade: u8,
        capability: Capability,
    ) -> Result<Option<IssuedKey>, sqlx::Error> {
        let new_key = keys::generate();
        let id = Uuid::now_v7();
        let inserted = sqlx::query(
            "INSERT INTO api_keys (id, tenant_id, label, key_prefix, key_hash, grade, capability) \
             SELECT $1, t.id, $3, $4, $5, $6, $7 FROM tenants t WHERE t.slug = $2 \
             RETURNING id",
        )
        .bind(id)
        .bind(tenant_slug)
        .bind(label)
        .bind(&new_key.display_prefix)
        .bind(&new_key.hash)
        .bind(i16::from(grade))
        .bind(capability.as_str())
        .fetch_optional(&self.pool)
        .await?;
        if inserted.is_none() {
            return Ok(None);
        }
        let Some(record) = self.key_by_id(id).await? else {
            return Ok(None);
        };
        Ok(Some(IssuedKey {
            record,
            plaintext: new_key.plaintext,
        }))
    }

    /// Revoking twice returns the same record with the first `revoked_at`: the caller asked for the
    /// key to be unusable and it is.
    pub async fn revoke_key(&self, id: Uuid) -> Result<Option<StoredKey>, sqlx::Error> {
        let _updated = sqlx::query(
            "UPDATE api_keys SET revoked_at = now() WHERE id = $1 AND revoked_at IS NULL",
        )
        .bind(id)
        .execute(&self.pool)
        .await?;
        // Read back rather than RETURNING: a join cannot be returned, and `None` here is the only
        // 404 the caller needs.
        let record = self.key_by_id(id).await?;
        if let Some(record) = &record {
            self.cache.write().await.remove(record.hash.as_slice());
        }
        Ok(record)
    }

    async fn key_by_id(&self, id: Uuid) -> Result<Option<StoredKey>, sqlx::Error> {
        let row = sqlx::query_as::<_, KeyRow>(key_select!("WHERE k.id = $1"))
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;
        Ok(row.and_then(KeyRow::into_stored))
    }
}

/// Whether Postgres refused the row as a duplicate of a unique constraint.
pub fn is_unique_violation(error: &sqlx::Error) -> bool {
    error
        .as_database_error()
        .and_then(|db| db.code())
        .is_some_and(|code| code.as_ref() == "23505")
}

/// Whether `last_used_at` should be written at `now`: never written, or older than `interval`.
fn should_touch(last: Option<Instant>, now: Instant, interval: Duration) -> bool {
    match last {
        None => true,
        Some(last) => now.saturating_duration_since(last) >= interval,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_use_is_written_and_a_burst_is_not() {
        let interval = Duration::from_secs(60);
        let now = Instant::now();
        assert!(should_touch(None, now, interval));
        assert!(!should_touch(Some(now), now, interval));
        assert!(!should_touch(
            Some(now),
            now + Duration::from_secs(59),
            interval
        ));
        assert!(should_touch(
            Some(now),
            now + Duration::from_secs(60),
            interval
        ));
    }
}
