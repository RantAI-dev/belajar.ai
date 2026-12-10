-- Teacher invitations: an admin hands a one-time code to a teacher, who then makes their own
-- account at /daftar/guru. Only the SHA-256 of the code is stored, as for setup codes.
CREATE TABLE teacher_invites (
    id          uuid PRIMARY KEY,
    code_hash   bytea NOT NULL,
    -- Who the invitation is for, in the admin's words ("Bu Ani, SMPN 3"). Never shown to the invitee.
    note        text NOT NULL DEFAULT '',
    created_by  uuid REFERENCES users (id) ON DELETE SET NULL,
    created_at  timestamptz NOT NULL DEFAULT now(),
    expires_at  timestamptz NOT NULL,
    used_at     timestamptz,
    used_by     uuid REFERENCES users (id) ON DELETE SET NULL,
    revoked_at  timestamptz,
    CHECK (used_at IS NULL OR revoked_at IS NULL)
);
CREATE UNIQUE INDEX uq_teacher_invites_code_hash ON teacher_invites (code_hash);
CREATE INDEX idx_teacher_invites_created_at ON teacher_invites (created_at DESC, id DESC);
