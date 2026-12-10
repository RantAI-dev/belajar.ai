//! One state for every route. Later slices add one `Arc<dyn XStore>` field here and one field in
//! `Deps`, and nothing else changes: `app()` is the only place that constructs it.

use std::sync::Arc;

use belajar_ports::accounts::AccountStore;
use belajar_ports::admin::AdminStore;
use belajar_ports::classes::ClassStore;
use belajar_ports::clock::Clock;
use belajar_ports::conversations::ConversationStore;
use belajar_ports::engine_admin::EngineAdmin;
use belajar_ports::eval::EvalStore;
use belajar_ports::google::GoogleSignInStore;
use belajar_ports::home::HomeStore;
use belajar_ports::invites::InviteStore;
use belajar_ports::lessons::LessonStore;
use belajar_ports::practice::PracticeStore;
use belajar_ports::progress::ProgressStore;
use belajar_ports::rewards::RewardStore;
use belajar_ports::setup::SetupStore;
use belajar_ports::upstream::Upstream;
use belajar_store_pg::Db;

use crate::config::Config;
use crate::google::GoogleClient;
use crate::login_limiter::LoginLimiter;

/// What `app()` needs from the outside world. `Db` is one pool behind every store trait, so a later
/// slice wraps `deps.db.clone()` in the `Arc<dyn XStore>` it needs.
pub struct Deps {
    pub db: Db,
    pub upstream: Arc<dyn Upstream>,
    pub clock: Arc<dyn Clock>,
    /// belajar-engine's admin API. `None` when no engine admin key is configured.
    pub engine_admin: Option<Arc<dyn EngineAdmin>>,
}

#[derive(Clone)]
pub struct AppState {
    pub db: Db,
    pub accounts: Arc<dyn AccountStore>,
    pub admin: Arc<dyn AdminStore>,
    pub setup: Arc<dyn SetupStore>,
    pub lessons: Arc<dyn LessonStore>,
    pub home: Arc<dyn HomeStore>,
    pub conversations: Arc<dyn ConversationStore>,
    pub practice: Arc<dyn PracticeStore>,
    pub google_sign_in: Arc<dyn GoogleSignInStore>,
    /// `None` when Google sign-in is not configured: the web app hides the button.
    pub google: Option<Arc<GoogleClient>>,
    pub progress: Arc<dyn ProgressStore>,
    pub eval: Arc<dyn EvalStore>,
    pub classes: Arc<dyn ClassStore>,
    pub invites: Arc<dyn InviteStore>,
    pub rewards: Arc<dyn RewardStore>,
    pub upstream: Arc<dyn Upstream>,
    pub clock: Arc<dyn Clock>,
    pub engine_admin: Option<Arc<dyn EngineAdmin>>,
    pub config: Config,
    pub limiter: Arc<LoginLimiter>,
}

impl AppState {
    /// The one constructor: `app()` calls it, tests call it.
    pub fn new(config: Config, deps: Deps) -> Self {
        // One Arc'd `Db` behind every store trait: the pool is shared, the traits are views of it.
        let db = Arc::new(deps.db);
        let google = config
            .google
            .clone()
            .and_then(|google| match GoogleClient::new(google) {
                Ok(client) => Some(Arc::new(client)),
                Err(err) => {
                    tracing::error!(code = "startup", error = %err, "google sign-in is off: its HTTP client failed to build");
                    None
                }
            });
        Self {
            db: db.as_ref().clone(),
            accounts: db.clone(),
            admin: db.clone(),
            setup: db.clone(),
            conversations: db.clone(),
            lessons: db.clone(),
            home: db.clone(),
            practice: db.clone(),
            google_sign_in: db.clone(),
            google,
            progress: db.clone(),
            eval: db.clone(),
            classes: db.clone(),
            invites: db.clone(),
            rewards: db,
            upstream: deps.upstream,
            clock: deps.clock.clone(),
            engine_admin: deps.engine_admin,
            config,
            limiter: Arc::new(LoginLimiter::new(deps.clock)),
        }
    }
}
