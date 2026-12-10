#![allow(clippy::unwrap_used, reason = "tests")]
#![allow(clippy::expect_used, reason = "tests")]

use belajar_core::grade::Grade;
use belajar_core::roles::{AccountStatus, Role};
use belajar_core::theme::ThemePreference;
use belajar_ports::accounts::AccountStore;
use belajar_ports::admin::{AdminStore, CodePurpose, NewCode, NewUser, UserChanges};
use belajar_ports::setup::{NewSuperadmin, SetupStore};
use belajar_ports::store::StoreError;
use belajar_store_pg::Db;
use chrono::{Duration, Utc};
use sqlx::PgPool;
use uuid::Uuid;

async fn db(pool: &PgPool) -> Db {
    Db::from_pool(pool.clone())
}

/// A whole account with the given role and status, for tests that start from a state the API
/// cannot reach in one step.
async fn insert_user(pool: &PgPool, username: &str, role: Role, status: AccountStatus) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO users (id, username, password_hash, role, status) VALUES ($1, $2, 'hash', $3, $4)",
    )
    .bind(id)
    .bind(username)
    .bind(role.as_str())
    .bind(status.as_str())
    .execute(pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO student_profiles (student_id, grade, nickname) VALUES ($1, 7, $2)")
        .bind(id)
        .bind(username)
        .execute(pool)
        .await
        .unwrap();
    id
}

#[sqlx::test(migrations = "../../migrations")]
async fn creating_a_student_is_case_insensitively_unique(pool: PgPool) {
    let db = db(&pool).await;
    let first = db
        .create_student("budi", "hash", "Budi", Grade::new(7).unwrap())
        .await
        .unwrap();
    assert_eq!(first.username, "budi");
    assert_eq!(first.grade.get(), 7);

    let again = db
        .create_student("BUDI", "hash", "Budi", Grade::new(7).unwrap())
        .await;
    assert!(
        matches!(again, Err(StoreError::Conflict)),
        "any case collides"
    );

    let fetched = db.get_student(first.id).await.unwrap();
    assert_eq!(fetched, first);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_missing_student_is_not_found_and_updates_keep_the_rest(pool: PgPool) {
    let db = db(&pool).await;
    assert!(matches!(
        db.get_student(Uuid::now_v7()).await,
        Err(StoreError::NotFound)
    ));
    assert!(matches!(
        db.password_hash(Uuid::now_v7()).await,
        Err(StoreError::NotFound)
    ));

    let student = db
        .create_student("siti", "hash", "Siti", Grade::new(3).unwrap())
        .await
        .unwrap();

    let updated = db
        .update_profile(student.id, None, Some(Grade::new(4).unwrap()), None)
        .await
        .unwrap();
    assert_eq!(updated.nickname, "Siti", "nickname untouched");
    assert_eq!(updated.grade.get(), 4);

    let updated = db
        .update_profile(student.id, Some("Sitii"), None, None)
        .await
        .unwrap();
    assert_eq!(updated.nickname, "Sitii");
    assert_eq!(updated.grade.get(), 4, "grade untouched");

    db.set_password_hash(student.id, "hash2").await.unwrap();
    assert_eq!(db.password_hash(student.id).await.unwrap(), "hash2");
    assert_eq!(
        db.find_login_by_identifier("siti")
            .await
            .unwrap()
            .unwrap()
            .password_hash,
        "hash2"
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn sessions_expire_and_the_current_one_survives_a_password_change(pool: PgPool) {
    let db = db(&pool).await;
    let student = db
        .create_student("rani", "hash", "Rani", Grade::new(8).unwrap())
        .await
        .unwrap();
    let now = Utc::now();

    let expires = now + Duration::try_days(30).unwrap();
    let a = db
        .create_session(student.id, &[1, 2, 3], expires)
        .await
        .unwrap();
    db.create_session(student.id, &[4, 5, 6], expires)
        .await
        .unwrap();
    db.create_session(
        student.id,
        &[7, 8, 9],
        now - Duration::try_hours(1).unwrap(),
    )
    .await
    .unwrap();
    assert_eq!(
        db.find_session(&[1, 2, 3], now).await.unwrap().unwrap(),
        belajar_ports::accounts::SessionRecord {
            session_id: a,
            student_id: student.id,
            role: belajar_core::roles::Role::Student,
            status: belajar_core::roles::AccountStatus::Active,
            must_change_password: false,
        }
    );
    assert!(
        db.find_session(&[7, 8, 9], now).await.unwrap().is_none(),
        "already expired"
    );
    assert!(db.find_session(&[9, 9], now).await.unwrap().is_none());

    // A password change keeps only the current session.
    db.delete_other_sessions(student.id, a).await.unwrap();
    assert!(db.find_session(&[1, 2, 3], now).await.unwrap().is_some());
    assert!(db.find_session(&[4, 5, 6], now).await.unwrap().is_none());

    db.delete_session(student.id, a).await.unwrap();
    assert!(db.find_session(&[1, 2, 3], now).await.unwrap().is_none());
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_theme_starts_at_system_and_changes_only_for_its_own_student(pool: PgPool) {
    let db = db(&pool).await;
    let budi = db
        .create_student("budi", "hash", "Budi", Grade::new(5).unwrap())
        .await
        .unwrap();
    let siti = db
        .create_student("siti", "hash", "Siti", Grade::new(5).unwrap())
        .await
        .unwrap();
    assert_eq!(budi.theme, ThemePreference::System);
    assert_eq!(
        db.get_student(siti.id).await.unwrap().theme,
        ThemePreference::System
    );

    let updated = db
        .update_profile(budi.id, None, None, Some(ThemePreference::Dark))
        .await
        .unwrap();
    assert_eq!(updated.theme, ThemePreference::Dark, "owner: changed");
    assert_eq!(updated.nickname, "Budi", "nickname untouched");
    assert_eq!(
        db.get_student(siti.id).await.unwrap().theme,
        ThemePreference::System,
        "another student's theme is untouched"
    );

    let kept = db
        .update_profile(budi.id, Some("Budi K"), None, None)
        .await
        .unwrap();
    assert_eq!(kept.theme, ThemePreference::Dark, "None keeps the theme");
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_last_active_superadmin_cannot_be_demoted_or_disabled(pool: PgPool) {
    let db = db(&pool).await;
    let owner = insert_user(&pool, "owner", Role::Superadmin, AccountStatus::Active).await;
    let second = insert_user(&pool, "second", Role::Superadmin, AccountStatus::Active).await;
    // The audit row names a real account: the one that keeps its superadmin role.
    let actor = owner;

    // Two active superadmins: demoting one leaves another, so it is allowed.
    let demoted = db
        .update_user(
            second,
            &UserChanges {
                role: Some(Role::Student),
                ..UserChanges::default()
            },
            actor,
            "req-1",
        )
        .await
        .unwrap();
    assert_eq!(demoted.role, Role::Student);

    // Now `owner` is the last one, and both removing paths are refused.
    for changes in [
        UserChanges {
            role: Some(Role::Admin),
            ..UserChanges::default()
        },
        UserChanges {
            status: Some(AccountStatus::Disabled),
            ..UserChanges::default()
        },
    ] {
        let err = db.update_user(owner, &changes, actor, "req-2").await;
        assert!(
            matches!(err, Err(StoreError::Conflict)),
            "the last superadmin was changed: {err:?}"
        );
    }
    let still = db.admin_user(owner).await.unwrap();
    assert_eq!(still.role, Role::Superadmin);
    assert_eq!(still.status, AccountStatus::Active);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_new_code_invalidates_the_older_one_and_each_works_once(pool: PgPool) {
    let db = db(&pool).await;
    let actor = insert_user(&pool, "owner", Role::Superadmin, AccountStatus::Active).await;
    let code = |hash: &'static [u8], expires_at| NewCode {
        code_hash: hash,
        purpose: CodePurpose::Activate,
        expires_at,
        created_by: actor,
    };
    let new = NewUser {
        username: "budi",
        nickname: "Budi",
        grade: Grade::new(7).unwrap(),
        email: Some("budi@example.com"),
        role: Role::Student,
    };
    let created = db
        .create_user(
            &new,
            &code(b"code-one", Utc::now() + Duration::days(7)),
            actor,
            "req-1",
        )
        .await
        .unwrap();
    assert_eq!(created.status, AccountStatus::PendingSetup);
    assert_eq!(created.email.as_deref(), Some("budi@example.com"));
    assert!(
        db.find_login_by_identifier("budi").await.unwrap().is_none(),
        "a pending account has no password to check"
    );

    // Issuing a newer code invalidates the first.
    db.issue_code(
        created.id,
        &code(b"code-two", Utc::now() + Duration::days(7)),
        actor,
        "req-2",
    )
    .await
    .unwrap();
    assert!(matches!(
        db.activate("budi", b"code-one", "hash-1", Utc::now()).await,
        Err(StoreError::NotFound)
    ));

    // A session made before activation does not survive it.
    db.create_session(created.id, b"session-hash", Utc::now() + Duration::days(1))
        .await
        .unwrap();
    let activated = db
        .activate("budi", b"code-two", "hash-2", Utc::now())
        .await
        .unwrap();
    assert_eq!(activated.status, AccountStatus::Active);
    assert!(!activated.must_change_password);
    assert_eq!(db.password_hash(created.id).await.unwrap(), "hash-2");
    assert!(
        db.find_session(b"session-hash", Utc::now())
            .await
            .unwrap()
            .is_none()
    );

    // The same code never works twice, and an expired one never works at all.
    assert!(matches!(
        db.activate("budi", b"code-two", "hash-3", Utc::now()).await,
        Err(StoreError::NotFound)
    ));
    db.issue_code(
        created.id,
        &code(b"code-three", Utc::now() - Duration::hours(1)),
        actor,
        "req-3",
    )
    .await
    .unwrap();
    assert!(matches!(
        db.activate("budi", b"code-three", "hash-4", Utc::now())
            .await,
        Err(StoreError::NotFound)
    ));

    // Login now finds the account by username or email, and a disabled one not at all.
    assert!(db.find_login_by_identifier("budi").await.unwrap().is_some());
    assert!(
        db.find_login_by_identifier("budi@example.com")
            .await
            .unwrap()
            .is_some()
    );
    db.update_user(
        created.id,
        &UserChanges {
            status: Some(AccountStatus::Disabled),
            ..UserChanges::default()
        },
        actor,
        "req-4",
    )
    .await
    .unwrap();
    assert!(
        db.find_login_by_identifier("budi").await.unwrap().is_none(),
        "a disabled account answers like a wrong password"
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_email_is_unique_regardless_of_case(pool: PgPool) {
    let db = db(&pool).await;
    let actor = insert_user(&pool, "owner", Role::Superadmin, AccountStatus::Active).await;
    let code = || NewCode {
        code_hash: b"hash",
        purpose: CodePurpose::Activate,
        expires_at: Utc::now() + Duration::days(7),
        created_by: actor,
    };
    let first = NewUser {
        username: "budi",
        nickname: "Budi",
        grade: Grade::new(7).unwrap(),
        email: Some("budi@example.com"),
        role: Role::Student,
    };
    db.create_user(&first, &code(), actor, "req-1")
        .await
        .unwrap();
    let second = NewUser {
        username: "budi2",
        ..first
    };
    let err = db.create_user(&second, &code(), actor, "req-2").await;
    assert!(matches!(err, Err(StoreError::Conflict)));
}

#[sqlx::test(migrations = "../../migrations")]
async fn setup_can_only_complete_once_and_only_with_the_stored_token(pool: PgPool) {
    let db = db(&pool).await;
    let new = NewSuperadmin {
        username: "owner",
        nickname: "Owner",
        email: "owner@example.com",
        grade: Grade::new(7).unwrap(),
        password_hash: "hash",
    };
    assert!(!db.has_superadmin().await.unwrap());
    assert!(db.prepare_bootstrap_token(b"right").await.unwrap());

    let wrong = db.complete_bootstrap(b"wrong", &new, "req-1").await;
    assert!(matches!(wrong, Err(StoreError::NotFound)));

    let first = db
        .complete_bootstrap(b"right", &new, "req-2")
        .await
        .unwrap();
    assert_eq!(first.role, Role::Superadmin);
    assert!(db.has_superadmin().await.unwrap());

    // The token is gone with the account: a second call has nothing to consume.
    let again = db.complete_bootstrap(b"right", &new, "req-3").await;
    assert!(matches!(again, Err(StoreError::NotFound)));
    assert!(!db.prepare_bootstrap_token(b"right").await.unwrap());
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_disabled_account_never_activates_itself_again(pool: PgPool) {
    let db = db(&pool).await;
    let actor = insert_user(&pool, "owner", Role::Superadmin, AccountStatus::Active).await;
    let student = insert_user(&pool, "sari", Role::Student, AccountStatus::Active).await;
    let reset = |hash: &'static [u8]| NewCode {
        code_hash: hash,
        purpose: CodePurpose::Reset,
        expires_at: Utc::now() + Duration::hours(24),
        created_by: actor,
    };

    // A reset code handed out before the account was disabled dies with the decision.
    db.issue_code(student, &reset(b"before-disable"), actor, "req-1")
        .await
        .unwrap();
    let disable = UserChanges {
        status: Some(AccountStatus::Disabled),
        ..UserChanges::default()
    };
    db.update_user(student, &disable, actor, "req-2")
        .await
        .unwrap();
    assert!(matches!(
        db.activate("sari", b"before-disable", "hash-1", Utc::now())
            .await,
        Err(StoreError::NotFound)
    ));

    // A code issued while it is disabled cannot turn it back on either.
    db.issue_code(student, &reset(b"while-disabled"), actor, "req-3")
        .await
        .unwrap();
    assert!(matches!(
        db.activate("sari", b"while-disabled", "hash-2", Utc::now())
            .await,
        Err(StoreError::NotFound)
    ));
}
