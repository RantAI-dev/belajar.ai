//! `ClassStore` on Postgres. Every teacher query joins `classes` on `teacher_id`, so another
//! teacher's class reads as missing; every student query goes through `class_members`.

use async_trait::async_trait;
use belajar_core::grade::Grade;
use belajar_ports::admin::{NewCode, NewUser};
use belajar_ports::classes::{
    Assignment, AssignmentMemberStatus, AssignmentProgress, Class, ClassMember, ClassStore,
    NewAssignment, StudentAssignment,
};
use belajar_ports::store::StoreError;
use chrono::{DateTime, Utc};
use serde_json::json;
use sqlx::postgres::PgRow;
use sqlx::{Postgres, Row};
use uuid::Uuid;

use crate::Db;
use crate::accounts::map_db_err;
use crate::admin::{insert_pending_user, write_audit};
use crate::practice::{parse_practice_type, practice_type_name};

fn internal(err: sqlx::Error) -> StoreError {
    StoreError::Internal(err.to_string())
}

fn drifted(text: &str) -> StoreError {
    StoreError::Internal(text.to_owned())
}

fn grade_of(value: i16) -> Result<Grade, StoreError> {
    u8::try_from(value)
        .ok()
        .and_then(|g| Grade::new(g).ok())
        .ok_or_else(|| drifted("a grade is outside 1..=12"))
}

fn count(value: i64) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

fn small(value: i16) -> u16 {
    u16::try_from(value).unwrap_or(0)
}

const CLASS_SELECT: &str = "SELECT c.id, c.name, c.grade, c.join_code, c.created_at, \
     (SELECT count(*) FROM class_members m WHERE m.class_id = c.id) AS member_count \
     FROM classes c";

fn class_of(row: &PgRow) -> Result<Class, StoreError> {
    Ok(Class {
        id: row.try_get("id").map_err(internal)?,
        name: row.try_get("name").map_err(internal)?,
        grade: grade_of(row.try_get("grade").map_err(internal)?)?,
        join_code: row.try_get("join_code").map_err(internal)?,
        member_count: count(row.try_get("member_count").map_err(internal)?),
        created_at: row.try_get("created_at").map_err(internal)?,
    })
}

async fn load_class<'e, E>(executor: E, teacher: Uuid, class: Uuid) -> Result<Class, StoreError>
where
    E: sqlx::Executor<'e, Database = Postgres>,
{
    let sql =
        format!("{CLASS_SELECT} WHERE c.id = $1 AND c.teacher_id = $2 AND c.archived_at IS NULL");
    let row = sqlx::query(&sql)
        .bind(class)
        .bind(teacher)
        .fetch_optional(executor)
        .await
        .map_err(internal)?
        .ok_or(StoreError::NotFound)?;
    class_of(&row)
}

/// Member rows with their progress. `$1` class, `$2` now; the caller adds the student filter.
const MEMBER_SELECT: &str = "SELECT u.id AS student_id, u.username, p.nickname, \
        u.status = 'pending_setup' AS pending, m.joined_at, \
        GREATEST( \
            (SELECT max(ps.created_at) FROM practice_sets ps WHERE ps.student_id = u.id), \
            (SELECT max(lp.updated_at) FROM lesson_progress lp WHERE lp.student_id = u.id), \
            (SELECT max(cv.updated_at) FROM conversations cv WHERE cv.student_id = u.id) \
        ) AS last_active_at, \
        (SELECT count(*) FROM practice_sets ps WHERE ps.student_id = u.id \
            AND ps.status = 'submitted' AND ps.submitted_at >= $2 - interval '7 days') \
            AS practice_week, \
        (SELECT round(100.0 * sum(ps.score_correct) / NULLIF(sum(ps.total_questions), 0)) \
            FROM practice_sets ps WHERE ps.student_id = u.id AND ps.status = 'submitted' \
            AND ps.submitted_at >= $2 - interval '30 days')::int AS score_month, \
        (SELECT count(DISTINCT ps.assignment_id) FROM practice_sets ps \
            JOIN assignments a ON a.id = ps.assignment_id \
            WHERE ps.student_id = u.id AND ps.status = 'submitted' AND a.class_id = $1) \
            AS assignments_done \
     FROM class_members m \
     JOIN users u ON u.id = m.student_id \
     JOIN student_profiles p ON p.student_id = u.id \
     WHERE m.class_id = $1";

fn member_of(row: &PgRow) -> Result<ClassMember, StoreError> {
    let score: Option<i32> = row.try_get("score_month").map_err(internal)?;
    Ok(ClassMember {
        student_id: row.try_get("student_id").map_err(internal)?,
        username: row.try_get("username").map_err(internal)?,
        nickname: row.try_get("nickname").map_err(internal)?,
        pending: row.try_get("pending").map_err(internal)?,
        joined_at: row.try_get("joined_at").map_err(internal)?,
        last_active_at: row.try_get("last_active_at").map_err(internal)?,
        practice_week: count(row.try_get("practice_week").map_err(internal)?),
        score_month: score.and_then(|s| u8::try_from(s.clamp(0, 100)).ok()),
        assignments_done: count(row.try_get("assignments_done").map_err(internal)?),
    })
}

const ASSIGNMENT_SELECT: &str = "SELECT a.id, a.class_id, a.title, a.subject_id, a.chapter_id, \
        a.topic, a.practice_type, a.total_questions, a.due_at, a.created_at, \
        (SELECT count(DISTINCT ps.student_id) FROM practice_sets ps \
            JOIN class_members m ON m.class_id = a.class_id AND m.student_id = ps.student_id \
            WHERE ps.assignment_id = a.id AND ps.status = 'submitted') AS done_count \
     FROM assignments a";

fn assignment_of(row: &PgRow) -> Result<Assignment, StoreError> {
    let practice_type: String = row.try_get("practice_type").map_err(internal)?;
    Ok(Assignment {
        id: row.try_get("id").map_err(internal)?,
        class_id: row.try_get("class_id").map_err(internal)?,
        title: row.try_get("title").map_err(internal)?,
        subject_id: row.try_get("subject_id").map_err(internal)?,
        chapter_id: row.try_get("chapter_id").map_err(internal)?,
        topic: row.try_get("topic").map_err(internal)?,
        practice_type: parse_practice_type(&practice_type)?,
        total_questions: small(row.try_get("total_questions").map_err(internal)?),
        due_at: row.try_get("due_at").map_err(internal)?,
        created_at: row.try_get("created_at").map_err(internal)?,
        done_count: count(row.try_get("done_count").map_err(internal)?),
    })
}

/// A student's progress on an assignment, from the `best_*` and `open_set` columns.
const PROGRESS_COLUMNS: &str = "best.id AS best_id, best.score_correct AS best_correct, \
        best.total_questions AS best_total, best.submitted_at AS best_at, \
        (SELECT ps.id FROM practice_sets ps WHERE ps.assignment_id = a.id \
            AND ps.student_id = $1 AND ps.status = 'ready' \
            ORDER BY ps.created_at DESC LIMIT 1) AS open_set";

/// `$1` is the student; joins the best submitted set of assignment `a`.
const BEST_JOIN: &str = "LEFT JOIN LATERAL ( \
        SELECT ps.id, ps.score_correct, ps.total_questions, ps.submitted_at FROM practice_sets ps \
        WHERE ps.assignment_id = a.id AND ps.student_id = $1 AND ps.status = 'submitted' \
        ORDER BY ps.score_correct DESC NULLS LAST, ps.submitted_at LIMIT 1) best ON true";

fn progress_of(row: &PgRow) -> Result<AssignmentProgress, StoreError> {
    let best: Option<Uuid> = row.try_get("best_id").map_err(internal)?;
    if let Some(practice_set_id) = best {
        let correct: Option<i16> = row.try_get("best_correct").map_err(internal)?;
        let total: i16 = row.try_get("best_total").map_err(internal)?;
        let at: Option<DateTime<Utc>> = row.try_get("best_at").map_err(internal)?;
        return Ok(AssignmentProgress::Done {
            practice_set_id,
            correct: small(correct.unwrap_or(0)),
            total: small(total),
            submitted_at: at.ok_or_else(|| drifted("a submitted set has no submitted_at"))?,
        });
    }
    let open: Option<Uuid> = row.try_get("open_set").map_err(internal)?;
    Ok(
        open.map_or(AssignmentProgress::NotStarted, |practice_set_id| {
            AssignmentProgress::Started { practice_set_id }
        }),
    )
}

#[async_trait]
impl ClassStore for Db {
    async fn list_classes(&self, teacher: Uuid) -> Result<Vec<Class>, StoreError> {
        let sql = format!(
            "{CLASS_SELECT} WHERE c.teacher_id = $1 AND c.archived_at IS NULL \
             ORDER BY c.created_at DESC, c.id DESC"
        );
        let rows = sqlx::query(&sql)
            .bind(teacher)
            .fetch_all(&self.pool)
            .await
            .map_err(internal)?;
        rows.iter().map(class_of).collect()
    }

    async fn create_class(
        &self,
        teacher: Uuid,
        name: &str,
        grade: Grade,
        join_code: &str,
        now: DateTime<Utc>,
    ) -> Result<Class, StoreError> {
        let id = Uuid::now_v7();
        let inserted = sqlx::query(
            "INSERT INTO classes (id, teacher_id, name, grade, join_code, created_at, updated_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $6)",
        )
        .bind(id)
        .bind(teacher)
        .bind(name)
        .bind(i16::from(grade.get()))
        .bind(join_code)
        .bind(now)
        .execute(&self.pool)
        .await;
        if let Err(err) = inserted {
            let taken = err.as_database_error().and_then(|e| e.constraint())
                == Some("uq_classes_join_code");
            return Err(if taken {
                StoreError::Conflict
            } else {
                internal(err)
            });
        }
        load_class(&self.pool, teacher, id).await
    }

    async fn get_class(&self, teacher: Uuid, class: Uuid) -> Result<Class, StoreError> {
        load_class(&self.pool, teacher, class).await
    }

    async fn replace_join_code(
        &self,
        teacher: Uuid,
        class: Uuid,
        join_code: &str,
    ) -> Result<Class, StoreError> {
        let updated = sqlx::query(
            "UPDATE classes SET join_code = $3, updated_at = now() \
             WHERE id = $1 AND teacher_id = $2 AND archived_at IS NULL",
        )
        .bind(class)
        .bind(teacher)
        .bind(join_code)
        .execute(&self.pool)
        .await;
        match updated {
            Ok(done) if done.rows_affected() == 0 => return Err(StoreError::NotFound),
            Ok(_) => {}
            Err(err) => {
                let taken = err.as_database_error().and_then(|e| e.constraint())
                    == Some("uq_classes_join_code");
                return Err(if taken {
                    StoreError::Conflict
                } else {
                    internal(err)
                });
            }
        }
        load_class(&self.pool, teacher, class).await
    }

    async fn class_members(
        &self,
        teacher: Uuid,
        class: Uuid,
        now: DateTime<Utc>,
    ) -> Result<Vec<ClassMember>, StoreError> {
        load_class(&self.pool, teacher, class).await?;
        let sql = format!("{MEMBER_SELECT} ORDER BY lower(p.nickname), u.id");
        let rows = sqlx::query(&sql)
            .bind(class)
            .bind(now)
            .fetch_all(&self.pool)
            .await
            .map_err(internal)?;
        rows.iter().map(member_of).collect()
    }

    async fn create_class_student(
        &self,
        teacher: Uuid,
        class: Uuid,
        new: &NewUser<'_>,
        code: &NewCode<'_>,
        request_id: &str,
        now: DateTime<Utc>,
    ) -> Result<ClassMember, StoreError> {
        let mut tx = self.pool.begin().await.map_err(internal)?;
        load_class(&mut *tx, teacher, class).await?;
        let student = insert_pending_user(&mut tx, new, code, teacher, request_id).await?;
        sqlx::query("INSERT INTO class_members (class_id, student_id) VALUES ($1, $2)")
            .bind(class)
            .bind(student)
            .execute(&mut *tx)
            .await
            .map_err(map_db_err)?;
        write_audit(
            &mut *tx,
            teacher,
            "class.student_added",
            Some(student),
            json!({ "classId": class }),
            request_id,
        )
        .await?;
        let sql = format!("{MEMBER_SELECT} AND u.id = $3");
        let row = sqlx::query(&sql)
            .bind(class)
            .bind(now)
            .bind(student)
            .fetch_one(&mut *tx)
            .await
            .map_err(internal)?;
        let member = member_of(&row)?;
        tx.commit().await.map_err(internal)?;
        Ok(member)
    }

    async fn class_student(
        &self,
        teacher: Uuid,
        class: Uuid,
        student: Uuid,
    ) -> Result<Uuid, StoreError> {
        let found: Option<Uuid> = sqlx::query_scalar(
            "SELECT m.student_id FROM class_members m JOIN classes c ON c.id = m.class_id \
             WHERE m.class_id = $1 AND c.teacher_id = $2 AND m.student_id = $3 \
               AND c.archived_at IS NULL",
        )
        .bind(class)
        .bind(teacher)
        .bind(student)
        .fetch_optional(&self.pool)
        .await
        .map_err(internal)?;
        found.ok_or(StoreError::NotFound)
    }

    async fn remove_member(
        &self,
        teacher: Uuid,
        class: Uuid,
        student: Uuid,
    ) -> Result<(), StoreError> {
        let removed = sqlx::query(
            "DELETE FROM class_members m USING classes c \
             WHERE m.class_id = c.id AND c.id = $1 AND c.teacher_id = $2 AND m.student_id = $3",
        )
        .bind(class)
        .bind(teacher)
        .bind(student)
        .execute(&self.pool)
        .await
        .map_err(internal)?;
        if removed.rows_affected() == 0 {
            return Err(StoreError::NotFound);
        }
        Ok(())
    }

    async fn join_class(
        &self,
        student: Uuid,
        join_code: &str,
        now: DateTime<Utc>,
    ) -> Result<(Uuid, String, Grade), StoreError> {
        let row = sqlx::query(
            "SELECT id, name, grade FROM classes WHERE join_code = $1 AND archived_at IS NULL",
        )
        .bind(join_code)
        .fetch_optional(&self.pool)
        .await
        .map_err(internal)?
        .ok_or(StoreError::NotFound)?;
        let class: Uuid = row.try_get("id").map_err(internal)?;
        sqlx::query(
            "INSERT INTO class_members (class_id, student_id, joined_at) VALUES ($1, $2, $3) \
             ON CONFLICT (class_id, student_id) DO NOTHING",
        )
        .bind(class)
        .bind(student)
        .bind(now)
        .execute(&self.pool)
        .await
        .map_err(internal)?;
        Ok((
            class,
            row.try_get("name").map_err(internal)?,
            grade_of(row.try_get("grade").map_err(internal)?)?,
        ))
    }

    async fn create_assignment(
        &self,
        teacher: Uuid,
        class: Uuid,
        new: &NewAssignment<'_>,
        now: DateTime<Utc>,
    ) -> Result<Assignment, StoreError> {
        load_class(&self.pool, teacher, class).await?;
        let id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO assignments (id, class_id, created_by, title, subject_id, chapter_id, \
                 topic, practice_type, total_questions, due_at, created_at, updated_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $11)",
        )
        .bind(id)
        .bind(class)
        .bind(teacher)
        .bind(new.title)
        .bind(new.subject_id)
        .bind(new.chapter_id)
        .bind(new.topic)
        .bind(practice_type_name(new.practice_type))
        .bind(i16::try_from(new.total_questions).unwrap_or(i16::MAX))
        .bind(new.due_at)
        .bind(now)
        .execute(&self.pool)
        .await
        .map_err(internal)?;
        let sql = format!("{ASSIGNMENT_SELECT} WHERE a.id = $1");
        let row = sqlx::query(&sql)
            .bind(id)
            .fetch_one(&self.pool)
            .await
            .map_err(internal)?;
        assignment_of(&row)
    }

    async fn update_assignment(
        &self,
        teacher: Uuid,
        class: Uuid,
        assignment: Uuid,
        changed: &NewAssignment<'_>,
        now: DateTime<Utc>,
    ) -> Result<Assignment, StoreError> {
        load_class(&self.pool, teacher, class).await?;
        let mut tx = self.pool.begin().await.map_err(internal)?;
        // Locks the row, so a set made for it in the meantime waits and sees the new fields.
        let current: Option<(String, Option<String>, String, String, i16)> = sqlx::query_as(
            "SELECT subject_id, chapter_id, topic, practice_type, total_questions \
             FROM assignments WHERE id = $1 AND class_id = $2 FOR UPDATE",
        )
        .bind(assignment)
        .bind(class)
        .fetch_optional(tx.as_mut())
        .await
        .map_err(internal)?;
        let Some((subject_id, chapter_id, topic, practice_type, total)) = current else {
            return Err(StoreError::NotFound);
        };
        let content_changed = subject_id != changed.subject_id
            || chapter_id.as_deref() != changed.chapter_id
            || topic != changed.topic
            || practice_type != practice_type_name(changed.practice_type)
            || i32::from(total) != i32::from(changed.total_questions);
        if content_changed {
            // A started set was made from the old fields: changing them would grade students
            // against an assignment they never saw.
            let started: bool = sqlx::query_scalar(
                "SELECT EXISTS (SELECT 1 FROM practice_sets WHERE assignment_id = $1)",
            )
            .bind(assignment)
            .fetch_one(tx.as_mut())
            .await
            .map_err(internal)?;
            if started {
                return Err(StoreError::Conflict);
            }
        }
        sqlx::query(
            "UPDATE assignments SET title = $2, subject_id = $3, chapter_id = $4, topic = $5, \
                 practice_type = $6, total_questions = $7, due_at = $8, updated_at = $9 \
             WHERE id = $1",
        )
        .bind(assignment)
        .bind(changed.title)
        .bind(changed.subject_id)
        .bind(changed.chapter_id)
        .bind(changed.topic)
        .bind(practice_type_name(changed.practice_type))
        .bind(i16::try_from(changed.total_questions).unwrap_or(i16::MAX))
        .bind(changed.due_at)
        .bind(now)
        .execute(tx.as_mut())
        .await
        .map_err(internal)?;
        tx.commit().await.map_err(internal)?;
        let sql = format!("{ASSIGNMENT_SELECT} WHERE a.id = $1");
        let row = sqlx::query(&sql)
            .bind(assignment)
            .fetch_one(&self.pool)
            .await
            .map_err(internal)?;
        assignment_of(&row)
    }

    async fn delete_assignment(
        &self,
        teacher: Uuid,
        class: Uuid,
        assignment: Uuid,
    ) -> Result<(), StoreError> {
        load_class(&self.pool, teacher, class).await?;
        let deleted = sqlx::query("DELETE FROM assignments WHERE id = $1 AND class_id = $2")
            .bind(assignment)
            .bind(class)
            .execute(&self.pool)
            .await
            .map_err(internal)?;
        if deleted.rows_affected() == 0 {
            return Err(StoreError::NotFound);
        }
        Ok(())
    }

    async fn list_assignments(
        &self,
        teacher: Uuid,
        class: Uuid,
    ) -> Result<Vec<Assignment>, StoreError> {
        load_class(&self.pool, teacher, class).await?;
        let sql = format!(
            "{ASSIGNMENT_SELECT} WHERE a.class_id = $1 ORDER BY a.created_at DESC, a.id DESC"
        );
        let rows = sqlx::query(&sql)
            .bind(class)
            .fetch_all(&self.pool)
            .await
            .map_err(internal)?;
        rows.iter().map(assignment_of).collect()
    }

    async fn assignment_status(
        &self,
        teacher: Uuid,
        class: Uuid,
        assignment: Uuid,
    ) -> Result<(Assignment, Vec<AssignmentMemberStatus>), StoreError> {
        load_class(&self.pool, teacher, class).await?;
        let sql = format!("{ASSIGNMENT_SELECT} WHERE a.id = $1 AND a.class_id = $2");
        let row = sqlx::query(&sql)
            .bind(assignment)
            .bind(class)
            .fetch_optional(&self.pool)
            .await
            .map_err(internal)?
            .ok_or(StoreError::NotFound)?;
        let found = assignment_of(&row)?;
        // The progress columns name the student as `$1`; here it is each member row's `u.id`.
        let sql = format!(
            "SELECT u.id AS student_id, u.username, p.nickname, {} \
             FROM class_members m \
             JOIN users u ON u.id = m.student_id \
             JOIN student_profiles p ON p.student_id = u.id \
             JOIN assignments a ON a.id = $1 \
             {} \
             WHERE m.class_id = $2 \
             ORDER BY lower(p.nickname), u.id",
            PROGRESS_COLUMNS.replace("$1", "u.id"),
            BEST_JOIN.replace("$1", "u.id"),
        );
        let rows = sqlx::query(&sql)
            .bind(assignment)
            .bind(class)
            .fetch_all(&self.pool)
            .await
            .map_err(internal)?;
        let members = rows
            .iter()
            .map(|row| {
                Ok(AssignmentMemberStatus {
                    student_id: row.try_get("student_id").map_err(internal)?,
                    username: row.try_get("username").map_err(internal)?,
                    nickname: row.try_get("nickname").map_err(internal)?,
                    progress: progress_of(row)?,
                })
            })
            .collect::<Result<Vec<_>, StoreError>>()?;
        Ok((found, members))
    }

    async fn student_assignments(
        &self,
        student: Uuid,
    ) -> Result<Vec<StudentAssignment>, StoreError> {
        let sql = format!(
            "SELECT sub.* FROM ( \
                 SELECT a.id, a.class_id, a.title, a.subject_id, a.chapter_id, a.topic, \
                        a.practice_type, a.total_questions, a.due_at, a.created_at, \
                        0::bigint AS done_count, c.name AS class_name, {PROGRESS_COLUMNS} \
                 FROM assignments a \
                 JOIN classes c ON c.id = a.class_id AND c.archived_at IS NULL \
                 JOIN class_members m ON m.class_id = c.id AND m.student_id = $1 \
                 {BEST_JOIN}) sub \
             ORDER BY (sub.best_id IS NOT NULL), sub.due_at NULLS LAST, sub.created_at DESC \
             LIMIT 50"
        );
        let rows = sqlx::query(&sql)
            .bind(student)
            .fetch_all(&self.pool)
            .await
            .map_err(internal)?;
        rows.iter()
            .map(|row| {
                Ok(StudentAssignment {
                    assignment: assignment_of(row)?,
                    class_name: row.try_get("class_name").map_err(internal)?,
                    progress: progress_of(row)?,
                })
            })
            .collect()
    }

    async fn student_assignment(
        &self,
        student: Uuid,
        assignment: Uuid,
    ) -> Result<Assignment, StoreError> {
        let sql = format!(
            "{ASSIGNMENT_SELECT} \
             JOIN classes c ON c.id = a.class_id AND c.archived_at IS NULL \
             JOIN class_members m ON m.class_id = c.id AND m.student_id = $2 \
             WHERE a.id = $1"
        );
        let row = sqlx::query(&sql)
            .bind(assignment)
            .bind(student)
            .fetch_optional(&self.pool)
            .await
            .map_err(internal)?
            .ok_or(StoreError::NotFound)?;
        assignment_of(&row)
    }
}
