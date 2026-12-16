use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

use actix_session::Session;
use actix_web::{
    HttpResponse, Result,
    web::{Data, Json, ThinData},
};
use sea_orm::{
    ActiveModelTrait,
    ActiveValue::Set,
    ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter, QuerySelect, RelationTrait,
    TransactionTrait,
    sea_query::{Expr, value::prelude::serde_json},
};
use serde::Deserialize;
use simple_webauthn::{
    Credential, Requirement, User,
    authentication::{
        AuthenticationRequest, AuthenticationResponse, AuthenticationState, SimpleCredential,
    },
    registration::{RegistrationRequest, RegistrationResponse, RegistrationState, Rp},
    start_authentication, verify_authentication, verify_registration,
};
use tokio::sync::Mutex;
use tracing::{Span, field, instrument};
use uuid::Uuid;

use crate::{
    AuthErrorType, ISSUED_AT_KEY, Origin, ServerErrorType, auth_error_with, internal_server_error,
    models, reject,
};

// All of this is arbitrary, it is just so the server doesn't crash if someone tries to DOS it.
// There is gonna be a proxy anyway to support https so it might handle throttling as well.
pub const STATE_TTL: Duration = Duration::from_secs(90);
pub const SWEEP_INTERVAL: Duration = Duration::from_secs(180);
const MAX_STATES: usize = 16384;

pub type AuthStates = Mutex<HashMap<Uuid, (Instant, AuthenticationState)>>;
pub type RegStates = Mutex<HashMap<Uuid, (Instant, RegistrationState)>>;

pub fn sweep<S>(map: &mut HashMap<Uuid, (Instant, S)>) {
    map.retain(|_, (created, _)| created.elapsed() < STATE_TTL);
}

fn insert_state<S>(map: &mut HashMap<Uuid, (Instant, S)>, key: Uuid, state: S) -> Result<()> {
    if map.len() >= MAX_STATES {
        sweep(map);
        if map.len() >= MAX_STATES {
            let span = Span::current();
            span.record("error.type", "TOO_BUSY");
            span.record("otel.status_code", "ERROR");
            span.record("otel.status_description", "TOO_BUSY");
            tracing::warn!(
                error.type = "TOO_BUSY",
                entries = map.len(),
                "webauthn state map full"
            );
            return Err(actix_web::error::ErrorServiceUnavailable("TOO_BUSY"));
        }
    }
    map.insert(key, (Instant::now(), state));
    Ok(())
}

fn verification_failed<E: std::error::Error>(err: E) -> actix_web::Error {
    let span = Span::current();
    span.record("auth.outcome", "rejected");
    span.record("auth.rejection_reason", "verification_failed");
    auth_error_with(err, AuthErrorType::VerificationFailed)
}

#[instrument(
    name = "auth.login_start",
    skip_all,
    fields(
        error.type = field::Empty,
        otel.status_code = field::Empty,
        otel.status_description = field::Empty,
    )
)]
pub async fn login_start(
    session: Session,
    rp: Data<Rp>,
    origin: Data<Origin>,
    auth: Data<AuthStates>,
) -> Result<Json<AuthenticationRequest>> {
    let random = Uuid::new_v4();

    let (ar, state) = start_authentication(rp.id.clone(), origin.0.clone(), Requirement::Required);

    insert_state(&mut *auth.lock().await, random, state)?;

    session
        .insert("webauthn_auth_state", random)
        .map_err(|err| internal_server_error(err, ServerErrorType::Unreachable))?;

    Ok(Json(ar))
}

#[instrument(
    name = "auth.login_finish",
    skip_all,
    fields(
        user.id = field::Empty,
        auth.outcome = field::Empty,
        auth.rejection_reason = field::Empty,
        error.type = field::Empty,
        otel.status_code = field::Empty,
        otel.status_description = field::Empty,
    )
)]
pub async fn login_finish(
    session: Session,
    response: Json<AuthenticationResponse>,
    db: ThinData<DatabaseConnection>,
    auth: Data<AuthStates>,
) -> Result<HttpResponse> {
    let serialized_state = session
        .remove("webauthn_auth_state")
        .ok_or_else(|| reject("no_state_in_session", AuthErrorType::NoState))?;

    let random: Uuid = serde_json::from_str(&serialized_state)
        .map_err(|err| internal_server_error(err, ServerErrorType::Corrupted))?;

    let cred_id = response.credential_id();

    let passkey = models::passkey::Entity::find_by_id(cred_id)
        .join(
            sea_orm::JoinType::InnerJoin,
            models::passkey::Relation::User.def(),
        )
        .filter(models::user::Column::IsDisabled.eq(false))
        .one(&*db)
        .await
        .map_err(|err| internal_server_error(err, ServerErrorType::Database))?
        .ok_or_else(|| reject("unknown_passkey_or_disabled_user", AuthErrorType::NoUser))?;

    Span::current().record("user.id", field::display(passkey.user_id));

    let cred = serde_json::from_value::<Credential>(passkey.passkey)
        .map(SimpleCredential::from)
        .map_err(|err| internal_server_error(err, ServerErrorType::Corrupted))?;

    let (created, state) = auth
        .lock()
        .await
        .remove(&random)
        .ok_or_else(|| reject("state_not_found", AuthErrorType::NoState))?;

    if created.elapsed() > STATE_TTL {
        return Err(reject("state_expired", AuthErrorType::NoState));
    }

    verify_authentication(response.into_inner(), state, &[cred]).map_err(verification_failed)?;

    // TODO: update counter?

    session
        .insert(ISSUED_AT_KEY, crate::now_ts())
        .map_err(|err| internal_server_error(err, ServerErrorType::Unreachable))?;
    session
        .insert("user_id", passkey.user_id)
        .map_err(|err| internal_server_error(err, ServerErrorType::Unreachable))?;

    Span::current().record("auth.outcome", "allowed");
    tracing::info!("login succeeded");

    Ok(HttpResponse::NoContent().finish())
}

#[instrument(name = "auth.logout", skip_all, fields(user.id = field::Empty))]
pub async fn logout(session: Session) -> HttpResponse {
    if let Ok(Some(user_id)) = session.get::<Uuid>("user_id") {
        Span::current().record("user.id", field::display(user_id));
    }

    session.purge();
    tracing::info!("session purged");

    HttpResponse::NoContent().finish()
}

#[derive(Deserialize)]
pub struct RegisterStartRequest {
    invite: String,
    name: String,
}

#[instrument(
    name = "auth.register_start",
    skip_all,
    fields(
        user.id = field::Empty,
        auth.outcome = field::Empty,
        auth.rejection_reason = field::Empty,
        error.type = field::Empty,
        otel.status_code = field::Empty,
        otel.status_description = field::Empty,
    )
)]
pub async fn register_start(
    session: Session,
    body: Json<RegisterStartRequest>,
    rp: Data<Rp>,
    origin: Data<Origin>,
    db: ThinData<DatabaseConnection>,
    reg: Data<RegStates>,
) -> Result<Json<RegistrationRequest>> {
    let body = body.into_inner();
    let random = Uuid::new_v4();

    let user = models::user::Entity::find()
        .filter(models::user::Column::InviteCode.eq(&body.invite))
        .filter(models::user::Column::IsDisabled.eq(false))
        .one(&*db)
        .await
        .map_err(|err| internal_server_error(err, ServerErrorType::Database))?
        .ok_or_else(|| reject("invalid_invite", AuthErrorType::NoInvite))?;

    Span::current().record("user.id", field::display(user.id));

    let (rr, state) = simple_webauthn::start_registration(
        (*rp.into_inner()).clone(),
        origin.0.clone(),
        User {
            id: user.id.into(),
            name: body.name.clone(),
            display_name: body.name,
        },
    );

    insert_state(&mut *reg.lock().await, random, state)?;

    session
        .insert("webauthn_reg_state", &(random, body.invite, user.id))
        .map_err(|err| internal_server_error(err, ServerErrorType::Unreachable))?;

    Span::current().record("auth.outcome", "allowed");

    Ok(Json(rr))
}

#[instrument(
    name = "auth.register_finish",
    skip_all,
    fields(
        user.id = field::Empty,
        auth.outcome = field::Empty,
        auth.rejection_reason = field::Empty,
        error.type = field::Empty,
        otel.status_code = field::Empty,
        otel.status_description = field::Empty,
    )
)]
pub async fn register_finish(
    session: Session,
    response: Json<RegistrationResponse>,
    db: ThinData<DatabaseConnection>,
    reg: Data<RegStates>,
) -> Result<HttpResponse> {
    let serialized_state = session
        .remove("webauthn_reg_state")
        .ok_or_else(|| reject("no_state_in_session", AuthErrorType::NoState))?;

    let (random, invite, user_id): (Uuid, String, Uuid) =
        serde_json::from_str(&serialized_state)
            .map_err(|err| internal_server_error(err, ServerErrorType::Corrupted))?;

    Span::current().record("user.id", field::display(user_id));

    let (created, state) = reg
        .lock()
        .await
        .remove(&random)
        .ok_or_else(|| reject("state_not_found", AuthErrorType::NoState))?;

    if created.elapsed() > STATE_TTL {
        return Err(reject("state_expired", AuthErrorType::NoState));
    }

    let credential =
        verify_registration(response.into_inner(), state).map_err(verification_failed)?;

    let passkey = models::passkey::ActiveModel {
        id: Set(credential.id().to_vec()),
        user_id: Set(user_id),
        passkey: Set(serde_json::to_value(credential)
            .map_err(|err| internal_server_error(err, ServerErrorType::Unreachable))?),
    };

    let tx = db
        .begin()
        .await
        .map_err(|err| internal_server_error(err, ServerErrorType::Database))?;

    passkey
        .insert(&tx)
        .await
        .map_err(|err| internal_server_error(err, ServerErrorType::Database))?;

    let result = models::user::Entity::update_many()
        .col_expr(models::user::Column::InviteCode, Expr::null())
        .filter(models::user::Column::InviteCode.eq(invite))
        .exec(&tx)
        .await
        .map_err(|err| internal_server_error(err, ServerErrorType::Database))?;

    if result.rows_affected == 0 {
        // The invite does not exist.
        return Err(reject("invite_invalid", AuthErrorType::NoInvite));
    }

    tx.commit()
        .await
        .map_err(|err| internal_server_error(err, ServerErrorType::Database))?;

    session
        .insert(ISSUED_AT_KEY, crate::now_ts())
        .map_err(|err| internal_server_error(err, ServerErrorType::Unreachable))?;
    session
        .insert("user_id", user_id)
        .map_err(|err| internal_server_error(err, ServerErrorType::Unreachable))?;

    Span::current().record("auth.outcome", "allowed");
    tracing::info!("passkey registered");

    Ok(HttpResponse::NoContent().finish())
}
