-- Progress & reward system: explorer levels, mascot accessories, streak shields, and bonus star
-- reasons. Lifetime stars stay in `star_ledger` (always > 0); spending is tracked separately in
-- `star_redemptions` so redeeming an item never lowers a student's explorer level.

ALTER TABLE star_ledger DROP CONSTRAINT IF EXISTS star_ledger_reason_check;
ALTER TABLE star_ledger ADD CONSTRAINT star_ledger_reason_check
    CHECK (reason IN ('practice', 'lesson', 'mission', 'sweep', 'weekly_goal', 'comeback'));

CREATE TABLE student_rewards (
    student_id          uuid PRIMARY KEY REFERENCES users (id) ON DELETE CASCADE,
    equipped_accessory  text NOT NULL DEFAULT 'default',
    streak_shields      smallint NOT NULL DEFAULT 0 CHECK (streak_shields BETWEEN 0 AND 2),
    created_at          timestamptz NOT NULL DEFAULT now(),
    updated_at          timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE student_unlocks (
    id          uuid PRIMARY KEY,
    student_id  uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    item_id     text NOT NULL,
    created_at  timestamptz NOT NULL DEFAULT now()
);
CREATE UNIQUE INDEX uq_student_unlocks_student_id_item_id
    ON student_unlocks (student_id, item_id);

CREATE TABLE star_redemptions (
    id          uuid PRIMARY KEY,
    student_id  uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    item_id     text NOT NULL,
    cost        integer NOT NULL CHECK (cost > 0),
    created_at  timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX idx_star_redemptions_student_id ON star_redemptions (student_id);

CREATE TABLE streak_shield_uses (
    id          uuid PRIMARY KEY,
    student_id  uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    on_date     date NOT NULL,
    created_at  timestamptz NOT NULL DEFAULT now()
);
CREATE UNIQUE INDEX uq_streak_shield_uses_student_id_on_date
    ON streak_shield_uses (student_id, on_date);
