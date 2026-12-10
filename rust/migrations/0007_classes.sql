-- The teacher area: classes, who is in them, and practice a teacher assigns to a class.
CREATE TABLE classes (
    id           uuid PRIMARY KEY,
    teacher_id   uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    name         text NOT NULL,
    grade        smallint NOT NULL CHECK (grade BETWEEN 1 AND 12),
    -- The code students type to join, normalized (uppercase, no dash). Shown as XXXX-XXXX.
    join_code    text NOT NULL,
    archived_at  timestamptz,
    created_at   timestamptz NOT NULL DEFAULT now(),
    updated_at   timestamptz NOT NULL DEFAULT now()
);
CREATE UNIQUE INDEX uq_classes_join_code ON classes (join_code);
CREATE INDEX idx_classes_teacher_id_created_at ON classes (teacher_id, created_at DESC, id DESC);

CREATE TABLE class_members (
    class_id    uuid NOT NULL REFERENCES classes (id) ON DELETE CASCADE,
    student_id  uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    joined_at   timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (class_id, student_id)
);
CREATE INDEX idx_class_members_student_id ON class_members (student_id);

-- A practice set every member of a class is asked to do: the same fields a student picks when
-- starting practice on their own.
CREATE TABLE assignments (
    id               uuid PRIMARY KEY,
    class_id         uuid NOT NULL REFERENCES classes (id) ON DELETE CASCADE,
    created_by       uuid REFERENCES users (id) ON DELETE SET NULL,
    title            text NOT NULL,
    subject_id       text NOT NULL,
    chapter_id       text,
    topic            text NOT NULL,
    practice_type    text NOT NULL
        CHECK (practice_type IN ('mcq_normal', 'mcq_multiple_correct', 'mcq_story', 'mcq_mixed')),
    total_questions  smallint NOT NULL CHECK (total_questions IN (5, 10, 15)),
    due_at           timestamptz,
    created_at       timestamptz NOT NULL DEFAULT now(),
    updated_at       timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX idx_assignments_class_id_created_at ON assignments (class_id, created_at DESC, id DESC);

-- The set a student generated for an assignment. A student's own practice has none.
ALTER TABLE practice_sets
    ADD COLUMN assignment_id uuid REFERENCES assignments (id) ON DELETE SET NULL;
CREATE INDEX idx_practice_sets_assignment_id ON practice_sets (assignment_id, student_id)
    WHERE assignment_id IS NOT NULL;
