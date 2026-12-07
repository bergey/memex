mod database;

use crate::database::save_auth_token;
use crate::database::users::*;
use crate::prelude::*;
use memex_shared::*;

use axum::{
  Json,
  extract::{Path, State},
  http::StatusCode,
};
use webauthn_rs::prelude::*;

lazy_static! {
  static ref WEBAUTHN: Webauthn = {
    let origin = std::env::var("PASSKEY_ORIGIN").unwrap_or("http://localhost:1234".to_string());
    let rp_origin = Url::parse(&origin).expect("Invalid URL");
    let rp_id = rp_origin.host_str().unwrap().to_string();
    let builder = WebauthnBuilder::new(&rp_id, &rp_origin).expect("Invalid configuration");
    builder.build().expect("Invalid configuration")
  };
}

/// new User, no prior credentials
pub async fn signup_start(State(pools): Pools) -> HttpResult<Json<CreationChallengeResponse>> {
  let mut transaction = pools.postgres.begin().await?;
  // TODO support multiple users, libraries
  // let user_id = create_user(&mut transaction).await?;
  // This User exists in the DB and owns Library 0
  let user_id = UserId::from_uuid(&uuid::Uuid::nil());
  let (to_client, server_secret) =
    WEBAUTHN.start_passkey_registration(user_id.to_uuid(), "TODO", "TODO", None)?;
  database::save_passkey_registration(&mut transaction, server_secret, user_id).await?;
  transaction.commit().await?;
  Ok(Json(to_client))
}

pub async fn signup_finish(
  State(db): Pools,
  body: Json<RegisterPublicKeyCredential>,
) -> HttpResult<Json<auth::AuthResponse>> {
  let attestation: AuthenticatorAttestationResponse<webauthn_rs_core::Registration> =
    AuthenticatorAttestationResponse::try_from(&body.0.response)?;
  let challenge = attestation.challenge();
  let mut transaction = db.postgres.begin().await?;
  let (reg, user_id) = database::read_passkey_registration(&mut transaction, &challenge)
    .await?
    .ok_or(HttpError {
      error: anyhow::anyhow!("registration not found or expired"),
      status_code: StatusCode::CONFLICT,
    })?;
  let passkey = WEBAUTHN
    .finish_passkey_registration(&body.0, &reg)
    .with_status(StatusCode::CONFLICT)?;
  database::save_passkey(&mut transaction, &passkey, user_id).await?; // delete registration
  let auth_token = AuthToken::random();
  save_auth_token(&mut transaction, auth_token, user_id).await?;
  transaction.commit().await?;
  Ok(Json(auth::AuthResponse {
    user_id, auth_token,
  }))
}

/// login on a device that has a passkey
pub async fn login_start(
  State(pools): Pools,
  Path(user_id): Path<UserId>,
) -> HttpResult<Json<RequestChallengeResponse>> {
  let mut transaction = pools.postgres.begin().await?;
  let passkeys = database::read_passkeys(&mut transaction, user_id).await?;
  let (to_client, server_secret) = WEBAUTHN.start_passkey_authentication(&passkeys)?;
  database::save_passkey_authentication(&mut transaction, server_secret, user_id).await?;
  transaction.commit().await?;
  Ok(Json(to_client))
}

pub async fn login_finish(
  State(db): Pools,
  body: Json<PublicKeyCredential>,
) -> HttpResult<Json<AuthToken>> {
  let attestation: AuthenticatorAssertionResponse<webauthn_rs_core::Authentication> =
    AuthenticatorAssertionResponse::try_from(&body.0.response)?;
  let challenge = attestation.challenge();
  let mut transaction = db.postgres.begin().await?;

  let (pka, user_id) = database::read_passkey_authentication(&mut transaction, &challenge)
    .await?
    .ok_or(HttpError {
      error: anyhow::anyhow!("registration not found or expired"),
      status_code: StatusCode::CONFLICT,
    })?;
  let _auth_info = WEBAUTHN.finish_passkey_authentication(&body.0, &pka)?;
  // TODO check signature counter?

  let auth_token = AuthToken::random();
  save_auth_token(&mut transaction, auth_token, user_id).await?;
  transaction.commit().await?;
  Ok(Json(auth_token))
}
