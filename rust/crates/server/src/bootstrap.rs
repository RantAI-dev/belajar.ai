//! The first-run bootstrap token. While no superadmin exists, startup replaces the one token row
//! with a fresh random token and logs it once, so an operator can open `/setup`. Once a superadmin
//! exists this does nothing, and the setup endpoints answer 404 forever.

use belajar_ports::setup::SetupStore;
use belajar_ports::store::StoreError;

use crate::tokens;

/// A fresh token when it was written, `None` when a superadmin already exists. The caller logs the
/// token; nothing else ever sees its plaintext.
pub async fn ensure_bootstrap_token(store: &dyn SetupStore) -> Result<Option<String>, StoreError> {
    if store.has_superadmin().await? {
        return Ok(None);
    }
    let token = tokens::new_bootstrap_token();
    let hash = tokens::hash_token(&tokens::normalize_code(&token));
    // `prepare` re-checks inside its transaction: a second server starting at the same moment
    // either writes its own token or learns that the first one won, and only the winner logs.
    if store.prepare_bootstrap_token(&hash).await? {
        Ok(Some(token))
    } else {
        Ok(None)
    }
}
