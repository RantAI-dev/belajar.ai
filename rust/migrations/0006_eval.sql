-- Eval runs of the answer-quality harness (`eval/`), queued from the admin pages and executed by
-- the eval worker. Results live here so the admin pages can list, compare and review them.
CREATE TABLE eval_runs (
    id            uuid PRIMARY KEY,
    kind          text NOT NULL CHECK (kind IN ('smoke', 'golden')),
    status        text NOT NULL CHECK (status IN ('queued', 'running', 'done', 'failed')),
    requested_by  uuid REFERENCES users (id) ON DELETE SET NULL,
    created_at    timestamptz NOT NULL DEFAULT now(),
    started_at    timestamptz,
    ended_at      timestamptz,
    git_commit    text,
    engine_host   text,
    total         integer NOT NULL DEFAULT 0,
    pass          integer NOT NULL DEFAULT 0,
    fail          integer NOT NULL DEFAULT 0,
    infra         integer NOT NULL DEFAULT 0,
    timed_out     boolean NOT NULL DEFAULT false,
    -- A short machine reason such as `worker_lost`; never a stack trace or upstream text.
    error         text
);
CREATE INDEX idx_eval_runs_created_at ON eval_runs (created_at DESC, id DESC);
-- One run at a time: the harness runs serially against the shared knowledge base.
CREATE UNIQUE INDEX uq_eval_runs_one_active ON eval_runs ((true))
    WHERE status IN ('queued', 'running');

CREATE TABLE eval_cases (
    run_id      uuid NOT NULL REFERENCES eval_runs (id) ON DELETE CASCADE,
    case_id     text NOT NULL,
    capability  text NOT NULL CHECK (capability IN ('ask', 'learn', 'practice')),
    category    text NOT NULL,
    grade       smallint NOT NULL,
    status      text NOT NULL CHECK (status IN ('pass', 'fail', 'infra')),
    elapsed_ms  integer NOT NULL,
    reason      text,
    preview     text NOT NULL,
    checks      jsonb NOT NULL DEFAULT '[]'::jsonb,
    PRIMARY KEY (run_id, case_id)
);

-- A person's verdict on one case of one run: the check was wrong, or the failure is real.
CREATE TABLE eval_reviews (
    run_id       uuid NOT NULL,
    case_id      text NOT NULL,
    verdict      text NOT NULL CHECK (verdict IN ('check_wrong', 'real_failure')),
    note         text NOT NULL DEFAULT '',
    reviewer_id  uuid REFERENCES users (id) ON DELETE SET NULL,
    reviewed_at  timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (run_id, case_id),
    FOREIGN KEY (run_id, case_id) REFERENCES eval_cases (run_id, case_id) ON DELETE CASCADE
);
