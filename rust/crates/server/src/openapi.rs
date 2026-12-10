//! The OpenAPI document: every route, every wire schema, in one place. Served at
//! `/v1/openapi.json`, printed by `--bin openapi`, and generated into `web/src/contracts` by
//! `scripts/gen-contracts.sh`.

use utoipa::OpenApi;

use crate::api_error::{ErrorBody, FieldError};
use crate::routes::activation::{self, ActivateRequest};
use crate::routes::admin::access::{
    self as access_routes, CreateEngineKeyRequest, CreateTenantRequest, EngineCapabilityDto,
    EngineKeyDto, EngineKeyListDto, IssuedEngineKeyDto, ListEngineKeysQuery, TenantDto,
    TenantListDto,
};
use crate::routes::admin::audit as audit_routes;
use crate::routes::admin::dto::{
    AdminUserDto, AdminUserListDto, AuditEntryDto, AuditListDto, CodePurposeDto, CreateUserRequest,
    CreatedUserDto, IssuedCodeDto, ListAuditQuery, ListUsersQuery, PatchUserRequest,
};
use crate::routes::admin::eval as eval_routes;
use crate::routes::admin::eval_dto::{
    ClaimedEvalRunDto, EvalCaseDto, EvalCaseStatusDto, EvalCheckDto, EvalCountsDto, EvalKindDto,
    EvalReviewDto, EvalRunDetailDto, EvalRunDto, EvalRunListDto, EvalRunStatusDto,
    FinishEvalRunRequest, QueueEvalRunRequest, ReviewCaseRequest, ReviewVerdictDto, WorkerCaseDto,
};
use crate::routes::admin::invites::{
    self as invite_routes, CreateInviteRequest, InviteStatusDto, IssuedInviteDto, TeacherInviteDto,
    TeacherInviteListDto,
};
use crate::routes::admin::users as admin_users;
use crate::routes::auth::{
    LoginRequest, LogoutRequest, PasswordChangeRequest, RegisterRequest, StudentDto,
};
use crate::routes::eval_worker;
use crate::routes::google_auth::GoogleSignInDto;
use crate::routes::google_signup::{CompleteGoogleSignupRequest, PendingGoogleSignupDto};
use crate::routes::health::Health as V1Health;
use crate::routes::home::{ContinueItemDto, HomeDto, MissionDto};
use crate::routes::lessons::{
    CompleteLessonRequest, CompleteLessonResponse, CreateLessonRequest, LessonDto,
    PatchLessonRequest,
};
use crate::routes::me::{PatchMeRequest, ThemePreferenceDto};
use crate::routes::practice::practice_dto::{
    OptionDto, PracticeResultDto, PracticeSetDto, PracticeSetListDto, PracticeSetSummaryDto,
    PracticeStatusDto, QuestionDto, QuestionKindDto, ResultItemDto, TopicMasteryDto,
    TopicMasteryListDto,
};
use crate::routes::practice::practice_generate::{
    GeneratePracticeRequest, ProgressEventDto, ReadyEventDto,
};
use crate::routes::practice::practice_submit::{SubmitAnswerDto, SubmitPracticeRequest};
use crate::routes::practice::{practice_generate, practice_submit, practice_views};
use crate::routes::progress_dto::{
    ActivityDto, ActivityWindowDto, BadgeDto, ChapterProgressDto, DayActivityDto, ExplorerLevelDto,
    PeriodSummaryDto, ProgressDto, RecentSessionDto, SessionKindDto, SubjectProgressDto,
    TopicProgressDto, WeeklyDayDto, WeeklyGoalDto,
};
use crate::routes::rewards::{
    EquipAccessoryRequest, RedeemRewardRequest, RewardItemDto, RewardItemKindDto, RewardsStateDto,
};
use crate::routes::root::{Health as RootHealth, Ready};
use crate::routes::setup::{SetupRequest, SetupStatusDto};
use crate::routes::subjects::{ChapterDto, ChaptersDto, SubjectDto, SubjectsDto};
use crate::routes::tanya::{
    ConversationDto, ConversationListDto, ConversationModeDto, CreateConversationRequest,
    MessageDto, MessageListDto, MessageRoleDto, RenameConversationRequest, SourceDto,
};
use crate::routes::tanya_messages::{DeltaData, SendMessageRequest};
use crate::routes::teacher::dto::{
    AddClassStudentRequest, AddedClassStudentDto, AssignmentDetailDto, AssignmentDto,
    AssignmentMemberDto, AssignmentProgressDto, AssignmentStateDto, ClassDetailDto, ClassDto,
    ClassListDto, ClassMemberDto, CreateAssignmentRequest, CreateClassRequest, JoinClassRequest,
    JoinedClassDto, StudentAssignmentDto, StudentAssignmentListDto,
};
use crate::routes::teacher::{
    assignments as teacher_assignments, catalog as teacher_catalog, classes as teacher_classes,
    student as class_student,
};
use crate::routes::teacher_signup::{self, TeacherSignupRequest};
use crate::routes::{
    auth, google_auth, google_signup, health, home, lessons, me, openapi, progress, rewards, root,
    setup, subjects, tanya, tanya_messages, tanya_pages,
};
use crate::wire::account::{AccountStatusDto, RoleDto};
use crate::wire::mastery::{MasteryLevelDto, TrendDto};

#[derive(OpenApi)]
#[openapi(
    info(
        title = "belajar.ai",
        version = env!("CARGO_PKG_VERSION"),
        description = "Accounts, profiles, sessions, subjects, guided lessons, the home screen, progress, conversations, streamed answers and practice sets for the learning app. Every error body has the same shape: { code, message, requestId, errors? }.",
    ),
    paths(
        auth::register,
        auth::login,
        auth::logout,
        auth::change_password,
        activation::activate,
        teacher_signup::signup,
        setup::get_status,
        setup::complete,
        admin_users::create,
        admin_users::list,
        admin_users::patch,
        admin_users::issue_code,
        audit_routes::list,
        invite_routes::create,
        invite_routes::list,
        invite_routes::revoke,
        access_routes::list_tenants,
        access_routes::create_tenant,
        access_routes::list_keys,
        access_routes::create_key,
        access_routes::revoke_key,
        eval_routes::list_runs,
        eval_routes::queue_run,
        eval_routes::get_run,
        eval_routes::review_case,
        eval_routes::clear_review,
        eval_worker::claim,
        eval_worker::finish,
        teacher_classes::list,
        teacher_classes::create,
        teacher_classes::get,
        teacher_classes::replace_join_code,
        teacher_classes::add_student,
        teacher_classes::issue_student_code,
        teacher_classes::remove_student,
        teacher_assignments::create,
        teacher_assignments::get,
        teacher_assignments::replace,
        teacher_assignments::delete,
        teacher_catalog::subjects,
        teacher_catalog::chapters,
        class_student::join,
        class_student::my_assignments,
        google_auth::google_status,
        google_auth::google_start,
        google_auth::google_callback,
        google_signup::get_pending,
        google_signup::complete,
        me::get_me,
        me::patch_me,
        subjects::list_subjects,
        subjects::list_chapters,
        lessons::create_lesson,
        lessons::get_lesson,
        lessons::patch_lesson,
        lessons::complete_lesson,
        home::get_home,
        progress::get_progress,
        rewards::redeem_reward,
        rewards::equip_accessory,
        tanya::create_conversation,
        tanya::get_conversation,
        tanya::patch_conversation,
        tanya::list_conversations,
        tanya_messages::post_message,
        tanya_messages::list_messages,
        tanya_pages::message_source_page,
        tanya_pages::message_source_figure,
        tanya_pages::widget_asset,
        practice_generate::create_practice_set,
        practice_views::list_practice_sets,
        practice_views::get_practice_set,
        practice_submit::submit_practice_set,
        practice_views::question_page,
        practice_views::topic_mastery,
        health::v1_health,
        root::health,
        root::ready,
        openapi::openapi_json,
    ),
    components(
        schemas(
            StudentDto,
            TeacherSignupRequest,
            CreateInviteRequest,
            InviteStatusDto,
            IssuedInviteDto,
            TeacherInviteDto,
            TeacherInviteListDto,
            RegisterRequest,
            LoginRequest,
            LogoutRequest,
            PasswordChangeRequest,
            RoleDto,
            AccountStatusDto,
            SetupStatusDto,
            SetupRequest,
            ActivateRequest,
            AdminUserDto,
            AdminUserListDto,
            CreatedUserDto,
            IssuedCodeDto,
            CodePurposeDto,
            CreateUserRequest,
            PatchUserRequest,
            ListUsersQuery,
            ListAuditQuery,
            AuditEntryDto,
            AuditListDto,
            TenantDto,
            TenantListDto,
            EngineKeyDto,
            EngineKeyListDto,
            IssuedEngineKeyDto,
            EngineCapabilityDto,
            CreateTenantRequest,
            CreateEngineKeyRequest,
            ListEngineKeysQuery,
            EvalKindDto,
            EvalRunStatusDto,
            EvalCaseStatusDto,
            ReviewVerdictDto,
            EvalCountsDto,
            EvalRunDto,
            EvalRunListDto,
            EvalCheckDto,
            EvalReviewDto,
            EvalCaseDto,
            EvalRunDetailDto,
            QueueEvalRunRequest,
            ReviewCaseRequest,
            WorkerCaseDto,
            FinishEvalRunRequest,
            ClaimedEvalRunDto,
            ClassDto,
            ClassListDto,
            CreateClassRequest,
            ClassMemberDto,
            AssignmentDto,
            ClassDetailDto,
            AddClassStudentRequest,
            AddedClassStudentDto,
            CreateAssignmentRequest,
            AssignmentStateDto,
            AssignmentProgressDto,
            AssignmentMemberDto,
            AssignmentDetailDto,
            JoinClassRequest,
            JoinedClassDto,
            StudentAssignmentDto,
            StudentAssignmentListDto,
            GoogleSignInDto,
            PendingGoogleSignupDto,
            CompleteGoogleSignupRequest,
            PatchMeRequest,
            ThemePreferenceDto,
            SubjectDto,
            SubjectsDto,
            ChapterDto,
            ChaptersDto,
            CreateLessonRequest,
            PatchLessonRequest,
            CompleteLessonRequest,
            LessonDto,
            CompleteLessonResponse,
            HomeDto,
            MissionDto,
            ContinueItemDto,
            CreateConversationRequest,
            RenameConversationRequest,
            ConversationModeDto,
            ConversationDto,
            ConversationListDto,
            MessageRoleDto,
            MessageDto,
            MessageListDto,
            SourceDto,
            SendMessageRequest,
            DeltaData,
            GeneratePracticeRequest,
            ProgressEventDto,
            ReadyEventDto,
            PracticeSetDto,
            PracticeSetSummaryDto,
            PracticeSetListDto,
            PracticeStatusDto,
            QuestionDto,
            QuestionKindDto,
            OptionDto,
            ResultItemDto,
            PracticeResultDto,
            SubmitPracticeRequest,
            SubmitAnswerDto,
            TopicMasteryDto,
            TopicMasteryListDto,
            MasteryLevelDto,
            TrendDto,
            ProgressDto,
            ExplorerLevelDto,
            WeeklyGoalDto,
            WeeklyDayDto,
            BadgeDto,
            RewardItemKindDto,
            RewardItemDto,
            RewardsStateDto,
            RedeemRewardRequest,
            EquipAccessoryRequest,
            PeriodSummaryDto,
            SubjectProgressDto,
            TopicProgressDto,
            ChapterProgressDto,
            ActivityDto,
            ActivityWindowDto,
            DayActivityDto,
            SessionKindDto,
            RecentSessionDto,
            ErrorBody,
            FieldError,
            RootHealth,
            Ready,
            V1Health,
        )
    ),
)]
pub struct ApiDoc;
