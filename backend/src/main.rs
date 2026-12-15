use std::{env, mem::DropGuard, process::exit};

use actix_cors::Cors;
use actix_session::{SessionExt, SessionMiddleware, storage::CookieSessionStore};
use actix_web::{
    App, HttpMessage, HttpResponse, HttpServer, Result,
    body::BoxBody,
    cookie::Key,
    dev::{ServiceRequest, ServiceResponse},
    middleware::{self, Next, NormalizePath},
    web::{Data, ThinData, post, scope},
};
use async_graphql::{EmptySubscription, Schema};
use async_graphql_actix_web::{GraphQLRequest, GraphQLResponse};
use base64::Engine;
use chrono::Utc;
use dotenv::dotenv;
use opentelemetry::trace::TracerProvider;
use opentelemetry_otlp::{Protocol, SpanExporter, WithExportConfig};
use opentelemetry_sdk::{Resource, trace::SdkTracerProvider};
use sea_orm::{
    ColumnTrait, ConnectOptions, Database, DatabaseConnection, EntityTrait, QueryFilter,
};
use strum::Display;
use tracing::{field, instrument};
use tracing_actix_web::TracingLogger;
use tracing_subscriber::{EnvFilter, layer::SubscriberExt, util::SubscriberInitExt};
use uuid::Uuid;

use crate::auth::{AuthStates, RegStates, SWEEP_INTERVAL};
use crate::graphql::AppSchema;

mod auth;
mod graphql;
mod models;

fn build_otel_provider() -> Option<SdkTracerProvider> {
    env::var("OTEL_EXPORTER_OTLP_ENDPOINT").ok()?;

    let exporter = SpanExporter::builder()
        .with_http()
        .with_protocol(Protocol::HttpBinary)
        .build()
        .expect("failed to build OTLP exporter");

    Some(
        SdkTracerProvider::builder()
            .with_batch_exporter(exporter)
            .with_resource(Resource::builder().build())
            .build(),
    )
}

fn init_tracing() -> Option<SdkTracerProvider> {
    let provider = build_otel_provider();
    let otel_layer = provider.as_ref().map(|p| {
        tracing_opentelemetry::layer().with_tracer(
            p.tracer(env::var("OTEL_SERVICE_NAME").expect("OTEL_SERVICE_NAME missing")),
        )
    });

    tracing_subscriber::registry()
        .with(EnvFilter::try_from_default_env().unwrap_or_else(|_| {
            EnvFilter::new("info,async_graphql=warn,sqlx=warn,opentelemetry_sdk=warn,opentelemetry-otlp=warn,reqwest=error,hyper_util=error")
        }))
        .with(
            tracing_tree::HierarchicalLayer::new(2)
                .with_targets(true)
                .with_bracketed_fields(true),
        )
        .with(otel_layer)
        .init();

    provider
}

const DEFAULT_SESSION_TTL_SECS: i64 = 60 * 60 * 24;
pub const ISSUED_AT_KEY: &str = "issued_at";

#[derive(Clone, Copy)]
pub struct SessionTtl(pub i64);

#[must_use]
pub fn now_ts() -> i64 {
    Utc::now().timestamp()
}

pub type SessionUser = models::user::Model;

#[derive(Clone)]
pub struct AuthUser(models::user::Model);

#[instrument(skip_all, fields(user_id = field::Empty))]
async fn require_auth(
    req: ServiceRequest,
    next: Next<BoxBody>,
) -> Result<ServiceResponse<BoxBody>> {
    let session = req.get_session();

    let ttl = req.app_data::<ThinData<SessionTtl>>().unwrap().0.0;

    let issued_at = session
        .get::<i64>(ISSUED_AT_KEY)
        .map_err(|err| internal_server_error(err, ServerErrorType::Unreachable))?
        .ok_or_else(|| auth_error(AuthErrorType::NoSession))?;

    if now_ts().saturating_sub(issued_at) > ttl {
        session.purge();
        return Err(auth_error(AuthErrorType::NoSession));
    }

    let user_id = session
        .get::<Uuid>("user_id")
        .map_err(|err| internal_server_error(err, ServerErrorType::Unreachable))?
        .ok_or_else(|| auth_error(AuthErrorType::NoSession))?;

    let db = req.app_data::<ThinData<DatabaseConnection>>().unwrap();

    let user = models::user::Entity::find_by_id(user_id)
        .filter(models::user::Column::IsDisabled.eq(false))
        .one(&**db)
        .await
        .map_err(|err| internal_server_error(err, ServerErrorType::Database))?
        .ok_or_else(|| auth_error(AuthErrorType::NoUser))?;

    tracing::Span::current().record("user_id", field::display(user.id));

    req.extensions_mut().insert(AuthUser(user));

    next.call(req).await
}

async fn graphql_panel() -> HttpResponse {
    HttpResponse::Ok()
        .content_type("text/html; charset=utf-8")
        .body(
            async_graphql::http::GraphiQLSource::build()
                .endpoint("/graphql")
                .finish(),
        )
}

async fn graphql(
    schema: actix_web::web::Data<AppSchema>,
    req: actix_web::HttpRequest,
    gql_req: GraphQLRequest,
) -> GraphQLResponse {
    let auth_user = req.extensions().get::<AuthUser>().cloned();

    let mut request = gql_req.into_inner();

    if let Some(user) = auth_user {
        request = request.data(user);
    }

    schema.execute(request).await.into()
}

#[derive(Clone)]
pub struct Origin(String);

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    let _ = dotenv();

    let otel = DropGuard::new(init_tracing(), |provider| {
        if let Some(p) = provider
            && p.shutdown().is_err()
        {
            tracing::error!("OTEL shutdown failed");
        }
    });

    if otel.is_none() {
        tracing::info!("OTEL not initialized");
    }

    let database_url = env::var("DATABASE_URL").expect("DATABASE_URL missing");
    let session_ttl = ThinData(SessionTtl(if let Ok(v) = env::var("SESSION_TTL") {
        v.parse().expect("SESSION_TTL must be an integer (seconds)")
    } else {
        tracing::warn!("SESSION_TTL not provided, defaulting to {DEFAULT_SESSION_TTL_SECS}s");
        DEFAULT_SESSION_TTL_SECS
    }));
    let session_key = env::var("SESSION_KEY").map_or_else(
        |_| {
            tracing::warn!("SESSION_KEY not provided, generating a temporary one");
            Key::generate()
        },
        |key| {
            Key::from(
                &base64::engine::general_purpose::STANDARD
                    .decode(key)
                    .expect("wrong SESSION_KEY"),
            )
        },
    );

    let origin = Origin(env::var("ORIGIN").expect("ORIGIN"));

    let rp = Data::new(simple_webauthn::registration::Rp {
        name: env::var("RP_ID").expect("RP_ID missing"),
        id: env::var("RP_ID").expect("RP_ID missing"),
    });

    let auth = Data::new(AuthStates::default());
    let reg = Data::new(RegStates::default());

    {
        let (auth, reg) = (auth.clone(), reg.clone());
        actix_web::rt::spawn(async move {
            let mut tick = actix_web::rt::time::interval(SWEEP_INTERVAL);
            loop {
                tick.tick().await;

                let mut guard = auth.lock().await;
                let initial_len = guard.len();
                if initial_len > 0 {
                    auth::sweep(&mut *guard);
                    let left = guard.len();
                    let removed = initial_len - left;
                    tracing::info!("Auth sweep, removed: {}, left: {}", removed, left);
                }

                let mut guard = reg.lock().await;
                let initial_len = guard.len();
                if initial_len > 0 {
                    auth::sweep(&mut *guard);
                    let left = guard.len();
                    let removed = initial_len - left;
                    tracing::info!("Reg sweep, removed: {}, left: {}", removed, left);
                }
            }
        });
    }

    let mut opt = ConnectOptions::new(database_url);
    opt.sqlx_logging(true)
        .sqlx_logging_level(log::LevelFilter::Debug);

    let db = ThinData(Database::connect(opt).await.unwrap_or_else(|err| {
        tracing::error!("Failed to connect to the database: {err}");
        exit(1)
    }));

    let schema = Schema::build(graphql::QueryRoot, graphql::MutationRoot, EmptySubscription)
        .data(db.clone())
        .extension(async_graphql::extensions::Tracing)
        .finish();

    HttpServer::new(move || {
        App::new()
            .app_data(db.clone())
            .app_data(session_ttl.clone())
            .app_data(actix_web::web::Data::new(schema.clone()))
            .app_data(rp.clone())
            .app_data(Data::new(origin.clone()))
            .app_data(auth.clone())
            .app_data(reg.clone())
            .wrap(
                Cors::default()
                    .allowed_origin(&origin.0)
                    .allow_any_method()
                    .allow_any_header()
                    .supports_credentials(),
            )
            .wrap(NormalizePath::new(
                actix_web::middleware::TrailingSlash::Trim,
            ))
            .wrap(
                SessionMiddleware::builder(CookieSessionStore::default(), session_key.clone())
                    .build(),
            )
            .wrap(TracingLogger::default())
            .service(
                scope("/auth")
                    .route("/login/start", post().to(auth::login_start))
                    .route("/login/finish", post().to(auth::login_finish))
                    .route("/logout", post().to(auth::logout))
                    .route("/register/start", post().to(auth::register_start))
                    .route("/register/finish", post().to(auth::register_finish)),
            )
            .service(
                actix_web::web::resource("/graphql")
                    .wrap(middleware::from_fn(require_auth))
                    .route(actix_web::web::get().to(graphql_panel))
                    .route(actix_web::web::post().to(graphql)),
            )
    })
    .bind(("127.0.0.1", 8080))?
    .run()
    .await
}

#[derive(Debug, Clone, Copy, Display)]
#[strum(serialize_all = "SCREAMING_SNAKE_CASE")]
pub enum ServerErrorType {
    /// Shouldn't be ever reached unless everything is broken.
    /// Includes: failed serialization of some struct, failed const query etc.
    Unreachable,
    Database,
    Corrupted,
}

#[must_use]
pub fn internal_server_error<T: std::error::Error>(err: T, t: ServerErrorType) -> actix_web::Error {
    tracing::error!(error = %err, kind = %t, "internal server error");
    actix_web::error::ErrorInternalServerError(t.to_string())
}

#[derive(Debug, Clone, Copy, Display)]
#[strum(serialize_all = "SCREAMING_SNAKE_CASE")]
pub enum AuthErrorType {
    NoState,
    NoUser,
    NoInvite,
    VerificationFailed,
    NoSession,
}

#[must_use]
pub fn auth_error_with<T: std::error::Error>(err: T, t: AuthErrorType) -> actix_web::Error {
    tracing::warn!(error = %err, kind = %t, "auth failure");
    actix_web::error::ErrorUnauthorized(t.to_string())
}

#[must_use]
pub fn auth_error(t: AuthErrorType) -> actix_web::Error {
    tracing::warn!(kind = %t, "auth failure");
    actix_web::error::ErrorUnauthorized(t.to_string())
}
