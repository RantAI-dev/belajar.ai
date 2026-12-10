-- Runtime-managed API keys, for when the engine has its own database. Without one it still runs
-- on PILOT_CLIENT_KEYS alone. The engine owns this schema: it is not the server's database.
-- Ids are UUIDv7 made by the engine. Times are timestamptz in UTC.

CREATE TABLE tenants (
    id          uuid PRIMARY KEY,
    slug        text NOT NULL,
    name        text NOT NULL,
    created_at  timestamptz NOT NULL DEFAULT now(),
    CONSTRAINT uq_tenants_slug UNIQUE (slug)
);

CREATE TABLE api_keys (
    id           uuid PRIMARY KEY,
    tenant_id    uuid NOT NULL REFERENCES tenants (id) ON DELETE CASCADE,
    label        text NOT NULL,
    -- First 8 characters after "bek_"; the rest of the key is never stored.
    key_prefix   text NOT NULL,
    -- SHA-256 of the whole key. The plaintext is shown once, at creation.
    key_hash     bytea NOT NULL,
    grade        smallint NOT NULL CHECK (grade BETWEEN 1 AND 12),
    capability   text NOT NULL CHECK (capability IN ('ask', 'learn', 'practice')),
    created_at   timestamptz NOT NULL DEFAULT now(),
    revoked_at   timestamptz,
    last_used_at timestamptz,
    CONSTRAINT uq_api_keys_key_hash UNIQUE (key_hash)
);
CREATE INDEX idx_api_keys_tenant_id ON api_keys (tenant_id);
