use std::{env, mem::DropGuard, sync::Arc};

use actix_cors::Cors;
use actix_session::{SessionExt, SessionMiddleware, storage::CookieSessionStore};
use actix_web::{
    App, HttpMessage, HttpResponse, HttpServer, Result,
    body::BoxBody,
    cookie::Key,
    dev::{ServiceRequest, ServiceResponse},
    middleware::{self, Next, NormalizePath},
    web::{Data, ThinData, get, post, scope},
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
    ColumnTrait, ConnectOptions, Database, DatabaseConnection, DatabaseTransaction, DbErr,
    EntityTrait, QueryFilter, TransactionTrait,
};
use strum::Display;
use tokio::sync::{RwLock, RwLockReadGuard};
use tracing_actix_web::TracingLogger;
use tracing_subscriber::{EnvFilter, layer::SubscriberExt, util::SubscriberInitExt};
use uuid::Uuid;

use crate::auth::{AuthStates, RegStates, SWEEP_INTERVAL};
use crate::graphql::{
    AppSchema,
    loaders::{invalidate_loaders, register_loaders},
};

mod auth;
mod graphql;
mod models;

const GIT_VERSION: &str =
    git_version::git_version!(args = ["--always", "--dirty"], fallback = "unknown");

fn service_name() -> String {
    env::var("OTEL_SERVICE_NAME").unwrap_or_else(|_| env!("CARGO_PKG_NAME").to_owned())
}

fn build_otel_provider() -> Option<SdkTracerProvider> {
    env::var("OTEL_EXPORTER_OTLP_ENDPOINT").ok()?;

    opentelemetry::global::set_text_map_propagator(
        opentelemetry_sdk::propagation::TraceContextPropagator::new(),
    );

    let exporter = SpanExporter::builder()
        .with_http()
        .with_protocol(Protocol::HttpBinary)
        .build()
        .expect("failed to build OTLP exporter");

    let resource = Resource::builder()
        .with_service_name(service_name())
        .with_attribute(opentelemetry::KeyValue::new("service.version", GIT_VERSION))
        .build();

    Some(
        SdkTracerProvider::builder()
            .with_batch_exporter(exporter)
            .with_resource(resource)
            .build(),
    )
}

fn init_tracing() -> Option<SdkTracerProvider> {
    let provider = build_otel_provider();
    let otel_layer = provider
        .as_ref()
        .map(|p| tracing_opentelemetry::layer().with_tracer(p.tracer(service_name())));

    tracing_subscriber::registry()
        .with(EnvFilter::try_from_default_env().unwrap_or_else(|_| {
            EnvFilter::new("info,opentelemetry=warn,reqwest=error,hyper_util=error")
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

pub struct AppRootSpan;

impl tracing_actix_web::RootSpanBuilder for AppRootSpan {
    fn on_request_start(request: &ServiceRequest) -> tracing::Span {
        tracing_actix_web::root_span!(request, user.id = tracing::field::Empty)
    }

    fn on_request_end<B: actix_web::body::MessageBody>(
        span: tracing::Span,
        outcome: &std::result::Result<ServiceResponse<B>, actix_web::Error>,
    ) {
        tracing_actix_web::DefaultRootSpanBuilder::on_request_end(span, outcome);
    }
}

pub struct OtelGraphql;

impl async_graphql::extensions::ExtensionFactory for OtelGraphql {
    fn create(&self) -> Arc<dyn async_graphql::extensions::Extension> {
        Arc::new(OtelGraphqlExtension)
    }
}

struct OtelGraphqlExtension;

#[async_graphql::async_trait::async_trait]
impl async_graphql::extensions::Extension for OtelGraphqlExtension {
    async fn request(
        &self,
        ctx: &async_graphql::extensions::ExtensionContext<'_>,
        next: async_graphql::extensions::NextRequest<'_>,
    ) -> async_graphql::Response {
        let span = tracing::info_span!(
            "graphql.request",
            otel.name = "graphql",
            graphql.operation.name = tracing::field::Empty,
            graphql.operation.type = tracing::field::Empty,
            graphql.error_count = tracing::field::Empty,
            error.type = tracing::field::Empty,
            otel.status_code = tracing::field::Empty,
            otel.status_description = tracing::field::Empty,
        );

        let run = async move {
            let response = next.run(ctx).await;
            let span = tracing::Span::current();
            span.record("graphql.error_count", response.errors.len());

            for error in &response.errors {
                let kind = if error.path.is_empty() {
                    "GRAPHQL_REQUEST_ERROR"
                } else {
                    "GRAPHQL_FIELD_ERROR"
                };
                span.record("error.type", kind);
                span.record("otel.status_code", "ERROR");
                span.record("otel.status_description", kind);
                tracing::warn!(error.type = kind, graphql.path = ?error.path, "graphql error");
                tracing::debug!(exception.message = %error.message, "graphql error detail");
            }

            response
        };

        tracing::Instrument::instrument(run, span).await
    }

    async fn parse_query(
        &self,
        ctx: &async_graphql::extensions::ExtensionContext<'_>,
        query: &str,
        variables: &async_graphql::Variables,
        next: async_graphql::extensions::NextParseQuery<'_>,
    ) -> async_graphql::ServerResult<async_graphql::parser::types::ExecutableDocument> {
        let document = next.run(ctx, query, variables).await?;

        let mut operations = document.operations.iter();
        if let (Some((name, operation)), None) = (operations.next(), operations.next()) {
            let span = tracing::Span::current();
            let kind = operation.node.ty.to_string();
            span.record("graphql.operation.type", &kind);
            if let Some(name) = name {
                span.record("graphql.operation.name", name.as_str());
                span.record("otel.name", format!("{kind} {name}"));
            } else {
                span.record("otel.name", kind);
            }
        }

        Ok(document)
    }
}

pub struct InvalidateLoadersGraphql;

impl async_graphql::extensions::ExtensionFactory for InvalidateLoadersGraphql {
    fn create(&self) -> Arc<dyn async_graphql::extensions::Extension> {
        Arc::new(InvalidateLoadersGraphqlExtension)
    }
}

struct InvalidateLoadersGraphqlExtension;

#[async_trait::async_trait]
impl async_graphql::extensions::Extension for InvalidateLoadersGraphqlExtension {
    async fn resolve(
        &self,
        ctx: &async_graphql::extensions::ExtensionContext<'_>,
        info: async_graphql::extensions::ResolveInfo<'_>,
        next: async_graphql::extensions::NextResolve<'_>,
    ) -> async_graphql::ServerResult<Option<async_graphql::Value>> {
        let is_mutation_field = info.parent_type == "Mutation";
        let result = next.run(ctx, info).await;

        if is_mutation_field {
            invalidate_loaders(ctx);
        }

        result
    }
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

async fn require_auth(
    req: ServiceRequest,
    next: Next<BoxBody>,
) -> Result<ServiceResponse<BoxBody>> {
    let user = authenticate(&req).await?;

    if let Some(root) = req.extensions().get::<tracing_actix_web::RootSpan>() {
        root.record("user.id", tracing::field::display(user.id));
    }
    req.extensions_mut().insert(AuthUser(user));

    next.call(req).await
}

#[tracing::instrument(
    name = "auth.authenticate",
    skip_all,
    fields(
        user.id = tracing::field::Empty,
        session.age_s = tracing::field::Empty,
        auth.outcome = tracing::field::Empty,
        auth.rejection_reason = tracing::field::Empty,
        error.type = tracing::field::Empty,
        otel.status_code = tracing::field::Empty,
        otel.status_description = tracing::field::Empty,
    )
)]
async fn authenticate(req: &ServiceRequest) -> Result<models::user::Model> {
    let span = tracing::Span::current();
    let session = req.get_session();
    let ttl = req.app_data::<ThinData<SessionTtl>>().unwrap().0.0;

    let issued_at = session
        .get::<i64>(ISSUED_AT_KEY)
        .map_err(|err| auth_failed(err, ServerErrorType::Unreachable))?
        .ok_or_else(|| reject("missing_issued_at", AuthErrorType::NoSession))?;

    let age = now_ts().saturating_sub(issued_at);
    span.record("session.age_s", age);
    if age > ttl {
        session.purge();
        return Err(reject("session_expired", AuthErrorType::NoSession));
    }

    let user_id = session
        .get::<Uuid>("user_id")
        .map_err(|err| auth_failed(err, ServerErrorType::Unreachable))?
        .ok_or_else(|| reject("missing_user_id", AuthErrorType::NoSession))?;
    span.record("user.id", tracing::field::display(user_id));

    let db = req.app_data::<ThinData<DatabaseConnection>>().unwrap();

    let user = models::user::Entity::find_by_id(user_id)
        .filter(models::user::Column::IsDisabled.eq(false))
        .one(&**db)
        .await
        .map_err(|err| auth_failed(err, ServerErrorType::Database))?
        .ok_or_else(|| reject("user_missing_or_disabled", AuthErrorType::NoUser))?;

    tracing::Span::current().record("user_id", tracing::field::display(user.id));

    span.record("auth.outcome", "allowed");
    Ok(user)
}

fn reject(reason: &'static str, t: AuthErrorType) -> actix_web::Error {
    let span = tracing::Span::current();
    span.record("auth.outcome", "rejected");
    span.record("auth.rejection_reason", reason);
    auth_error(t)
}

fn auth_failed<T: std::error::Error>(err: T, t: ServerErrorType) -> actix_web::Error {
    tracing::Span::current().record("auth.outcome", "error");
    internal_server_error(err, t)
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

// Cursed
pub struct RequestTx(RwLock<Option<DatabaseTransaction>>);
pub type TxGuard<'a> = RwLockReadGuard<'a, DatabaseTransaction>;

impl RequestTx {
    #[must_use]
    pub fn new(tx: DatabaseTransaction) -> Self {
        Self(RwLock::new(Some(tx)))
    }

    /// # Errors
    /// Returns an error if the inner transaction has already been finished.
    pub async fn get(&self) -> Result<TxGuard<'_>, DbErr> {
        RwLockReadGuard::try_map(self.0.read().await, Option::as_ref)
            .map_err(|_| DbErr::Custom("transaction already finished".into()))
    }

    /// # Errors
    /// Returns a database error if the commit fails.
    pub async fn finish(&self, commit: bool) -> Result<(), DbErr> {
        match self.0.write().await.take() {
            Some(tx) if commit => tx.commit().await,
            _ => Ok(()),
        }
    }
}

async fn graphql(
    schema: actix_web::web::Data<AppSchema>,
    db: ThinData<DatabaseConnection>,
    req: actix_web::HttpRequest,
    gql_req: GraphQLRequest,
) -> actix_web::Result<GraphQLResponse> {
    let auth_user = req.extensions().get::<AuthUser>().cloned();

    let mut request = gql_req.into_inner();

    let tx =
        Arc::new(RequestTx::new(db.begin().await.map_err(|e| {
            internal_server_error(e, ServerErrorType::Database)
        })?));

    if let Some(user) = auth_user {
        request = request.data(user);
    }

    request = register_loaders(request.data(tx.clone()), &tx);

    let response = schema.execute(request).await;

    tx.finish(response.is_ok())
        .await
        .map_err(|e| internal_server_error(e, ServerErrorType::Database))?;

    Ok(response.into())
}

#[derive(Clone)]
pub struct Origin(String);

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    let _ = dotenv();

    let otel = DropGuard::new(init_tracing(), |provider| {
        if let Some(p) = provider
            && let Err(err) = p.shutdown()
        {
            tracing::error!(exception.message = %err, "failed to flush traces on shutdown");
        }
    });

    if otel.is_none() {
        tracing::info!("OTEL_EXPORTER_OTLP_ENDPOINT not set, traces won't be exported");
    }

    let database_url = env::var("DATABASE_URL").expect("DATABASE_URL missing");
    let session_ttl = ThinData(SessionTtl(if let Ok(v) = env::var("SESSION_TTL") {
        v.parse().expect("SESSION_TTL must be an integer (seconds)")
    } else {
        tracing::warn!(
            session.ttl_s = DEFAULT_SESSION_TTL_SECS,
            "SESSION_TTL not set, using default"
        );
        DEFAULT_SESSION_TTL_SECS
    }));
    let session_key = env::var("SESSION_KEY").map_or_else(
        |_| {
            tracing::warn!("SESSION_KEY not set, sessions will not survive a restart");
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
            macro_rules! sweep_store {
                ($store:expr, $name:literal) => {{
                    let mut guard = $store.lock().await;
                    let before = guard.len();
                    if before > 0 {
                        let span = tracing::info_span!(
                            parent: None,
                            "auth.state.sweep",
                            store = $name,
                            entries.before = before,
                            entries.removed = tracing::field::Empty,
                            entries.remaining = tracing::field::Empty,
                        );
                        span.in_scope(|| {
                            auth::sweep(&mut *guard);
                            let left = guard.len();
                            span.record("entries.removed", before - left);
                            span.record("entries.remaining", left);
                            tracing::debug!("sweep finished");
                        });
                    }
                }};
            }

            let mut tick = actix_web::rt::time::interval(SWEEP_INTERVAL);
            loop {
                tick.tick().await;
                sweep_store!(auth, "authentication");
                sweep_store!(reg, "registration");
            }
        });
    }

    let mut opt = ConnectOptions::new(database_url);
    opt.sqlx_logging(true)
        .sqlx_logging_level(log::LevelFilter::Debug);

    let connect_span = tracing::info_span!(
        "db.connect",
        otel.kind = "client",
        error.type = tracing::field::Empty,
        otel.status_code = tracing::field::Empty,
    );
    let connection = tracing::Instrument::instrument(Database::connect(opt), connect_span.clone())
        .await
        .map_err(|err| {
            connect_span.record("error.type", "DATABASE");
            connect_span.record("otel.status_code", "ERROR");
            connect_span.in_scope(|| {
                tracing::error!(exception.message = %err, "database connection failed");
            });
            std::io::Error::other(err)
        })?;
    drop(connect_span);
    let db = ThinData(connection);

    let schema = Schema::build(graphql::QueryRoot, graphql::MutationRoot, EmptySubscription)
        .data(db.clone())
        .extension(OtelGraphql)
        .finish();

    tracing::info!(
        server.address = "127.0.0.1",
        server.port = 8080,
        "starting server"
    );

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
            .wrap(TracingLogger::<AppRootSpan>::new())
            .route(
                "/health",
                get().to(|| async { actix_web::HttpResponse::NoContent().finish() }),
            )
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
                    .route(get().to(graphql_panel))
                    .route(post().to(graphql)),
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
    let span = tracing::Span::current();
    span.record("error.type", tracing::field::display(t));
    span.record("otel.status_code", "ERROR");
    span.record("otel.status_description", tracing::field::display(t));
    tracing::error!(exception.message = %err, error.type = %t, "internal server error");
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
    tracing::Span::current().record("error.type", tracing::field::display(t));
    tracing::warn!(exception.message = %err, error.type = %t, "authentication rejected");
    actix_web::error::ErrorUnauthorized(t.to_string())
}

#[must_use]
pub fn auth_error(t: AuthErrorType) -> actix_web::Error {
    tracing::Span::current().record("error.type", tracing::field::display(t));
    tracing::warn!(error.type = %t, "authentication rejected");
    actix_web::error::ErrorUnauthorized(t.to_string())
}
