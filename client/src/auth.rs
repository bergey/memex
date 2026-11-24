use crate::disk::open_database;
use crate::prelude::*;
use crate::sync::ToWorker;
use memex_shared::auth::AuthResponse;
use memex_shared::{AuthToken, UserId};

use indexed_db_futures::prelude::*;
use indexed_db_futures::transaction::TransactionMode;
use wasm_bindgen::prelude::*;

pub async fn signup(mut tx: BrowserPort<ToWorker>) {
  if let Some(resp) = signup_passkey().await.log_error()
    && let Some(resp) = serde_wasm_bindgen::from_value::<AuthResponse>(resp).log_error()
  {
    save_user_id(resp.user_id);
    debug!("saved user id, trying to connect WS");
    tx.send(&ToWorker::Authenticate(resp.auth_token))
  }
}

pub async fn login(mut tx: BrowserPort<ToWorker>) {
  if let Some(user_id) = load_user_id()
    && let Some(resp) = login_passkey(user_id.to_string()).await.log_error()
    && let Some(token) = serde_wasm_bindgen::from_value::<AuthToken>(resp).log_error() {
      tx.send(&ToWorker::Authenticate(token));
    }
}

pub async fn load_auth_token() -> Option<AuthToken> {
  let db = open_database().await.log_error()?;
  let tx = db
    .transaction("account")
    .with_mode(TransactionMode::Readonly)
    .build()
    .log_error()?;
  let store = tx.object_store("account").log_error()?;
  let token = store.get("auth_token").serde().log_error()?.await.log_error()?;
  tx.commit().await.log_error()?;
  token
}

pub async fn save_auth_token(auth_token: AuthToken) -> Option<()> {
  let db = open_database().await.log_error()?;
  let tx = db
    .transaction("account")
    .with_mode(TransactionMode::Readwrite)
    .build()
    .log_error()?;
  let store = tx.object_store("account").log_error()?;
  store.put(auth_token).with_key("auth_token".to_string()).serde().log_error()?.await.log_error()?;
  tx.commit().await.log_error()?;
  Some(())
}

pub fn load_user_id() -> Option<UserId> {
  let storage = local_storage()?;
  let s = storage.get_item("user_id").log_error().flatten()?;
  UserId::from_str(s.as_ref())
}

pub fn save_user_id(user_id: UserId) {
  if let Some(storage) = local_storage() {
    storage
      .set_item("user_id", &user_id.to_string())
      .log_error();
  }
}

#[wasm_bindgen(module = "/src/auth.js")]
extern "C" {
  #[wasm_bindgen(catch)]
  pub async fn signup_passkey() -> std::result::Result<JsValue, JsValue>;
}

#[wasm_bindgen(module = "/src/auth.js")]
extern "C" {
  #[wasm_bindgen(catch)]
  pub async fn login_passkey(user_id: String) -> std::result::Result<JsValue, JsValue>;
}
