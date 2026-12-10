//! The seams between the server and the outside world: the upstream learning API, the clock and
//! (added per slice, one file each) the student-scoped stores. Implementations live in
//! `belajar-upstream`, `belajar-store-pg` and the test doubles; the server only sees these traits.

pub mod accounts;
pub mod admin;
pub mod classes;
pub mod clock;
pub mod conversations;
pub mod engine_admin;
pub mod eval;
pub mod google;
pub mod home;
pub mod invites;
pub mod lessons;
pub mod practice;
pub mod progress;
pub mod rewards;
pub mod setup;
pub mod store;
pub mod upstream;

pub use accounts::{AccountStore, LoginRecord, SessionRecord, StudentAccount};
pub use admin::{
    AdminStore, AdminUser, AuditEntry, CodePurpose, NewCode, NewUser, UserChanges, UserFilter,
};
pub use classes::{
    Assignment, AssignmentMemberStatus, AssignmentProgress, Class, ClassMember, ClassStore,
    NewAssignment, StudentAssignment,
};
pub use clock::{Clock, SystemClock};
pub use conversations::{
    Conversation, ConversationMode, ConversationStore, Message, MessageRole, NewMessage, Page,
    PageCursor,
};
pub use engine_admin::{
    EngineAdmin, EngineAdminError, EngineKey, IssuedEngineKey, KeyPage, NewEngineKey, Tenant,
};
pub use eval::{
    EvalCase, EvalCaseStatus, EvalCheck, EvalCounts, EvalKind, EvalOutcome, EvalReview, EvalRun,
    EvalRunStatus, EvalStore, NewEvalCase, ReviewVerdict,
};
pub use google::{GoogleAttempt, GoogleSignInStore, NewGoogleStudent, PendingGoogleSignup};
pub use home::{ContinueItem, HomeData, HomeStore, MissionCounts, MissionKind};
pub use lessons::{Lesson, LessonStep, LessonStore};
pub use practice::{
    GradedAnswer, NewPracticeSet, PracticeSetStatus, PracticeSetSummary, PracticeStore,
    StoredPracticeAnswer, StoredPracticeSet, SubmitRecord, TopicMasteryEntry,
};
pub use progress::{
    ChapterProgress, DayActivity, ProgressData, ProgressStore, ProgressWindows, RecentSession,
    SessionKind, Tally, TopicProgress,
};
pub use rewards::{RewardError, RewardStore, StudentRewards};
pub use setup::{NewSuperadmin, SetupStore};
pub use store::StoreError;
pub use upstream::Upstream;
