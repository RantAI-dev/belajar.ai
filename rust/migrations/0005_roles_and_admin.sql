-- Four roles, account status, one-time setup and reset codes, the first-run bootstrap token and
-- an audit trail. A student row keeps working exactly as before: role student, status active.

ALTER TABLE users DROP CONSTRAINT users_role_check;
ALTER TABLE users ADD CONSTRAINT users_role_check
    CHECK (role IN ('student', 'teacher', 'admin', 'superadmin'));

-- active: may sign in. pending_setup: an admin made the account but it has no password yet.
-- disabled: no session and login answers like a wrong password.
ALTER TABLE users ADD COLUMN status text NOT NULL DEFAULT 'active'
    CHECK (status IN ('active', 'pending_setup', 'disabled'));

-- Admin-created accounts may carry an email, which can also be the login name. Stored lowercased;
-- two accounts can never share one, regardless of case.
ALTER TABLE users ADD COLUMN email text;
CREATE UNIQUE INDEX uq_users_email ON users (lower(email)) WHERE email IS NOT NULL;

-- Set when a password must be replaced before anything else works (see the session extractor).
ALTER TABLE users ADD COLUMN must_change_password boolean NOT NULL DEFAULT false;

-- Accounts created by an admin have no password until activation.
ALTER TABLE users ALTER COLUMN password_hash DROP NOT NULL;

-- An activate code lets a pending_setup account choose its first password; a reset code does the
-- same for someone who forgot theirs. Only the SHA-256 is stored.
CREATE TABLE setup_codes (
    id          uuid PRIMARY KEY,
    user_id     uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    purpose     text NOT NULL CHECK (purpose IN ('activate', 'reset')),
    code_hash   bytea NOT NULL,
    expires_at  timestamptz NOT NULL,
    used_at     timestamptz,
    created_by  uuid REFERENCES users (id) ON DELETE SET NULL,
    created_at  timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX idx_setup_codes_user_id ON setup_codes (user_id);

-- The first-run token: one row at most, replaced on every start while no superadmin exists.
CREATE TABLE bootstrap_tokens (
    id          uuid PRIMARY KEY,
    token_hash  bytea NOT NULL,
    created_at  timestamptz NOT NULL DEFAULT now()
);
-- A unique index on a constant allows at most one row, whatever its id.
CREATE UNIQUE INDEX uq_bootstrap_tokens_single ON bootstrap_tokens ((true));

-- Who did what to whose account. Never holds a password or a code: those are one-way hashed above.
CREATE TABLE audit_log (
    id              uuid PRIMARY KEY,
    actor_id        uuid REFERENCES users (id) ON DELETE SET NULL,
    action          text NOT NULL,
    target_user_id  uuid REFERENCES users (id) ON DELETE SET NULL,
    detail          jsonb NOT NULL DEFAULT '{}'::jsonb,
    request_id      text,
    created_at      timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX idx_audit_log_created_at ON audit_log (created_at DESC, id DESC);
