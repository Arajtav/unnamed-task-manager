#![allow(clippy::too_many_arguments)]
#![allow(clippy::unused_async_trait_impl)]
#![allow(clippy::unused_async)]
#![allow(clippy::too_many_lines)]

use std::{borrow::Borrow, sync::Arc};

use async_graphql::{
    Context, EmptySubscription, Error, ErrorExtensions, QueryPathNode, QueryPathSegment, Schema,
};

mod guards;
pub mod loaders;
mod models;
mod mutation;
mod query;
mod validators;

pub use mutation::MutationRoot;
pub use query::QueryRoot;

use crate::{AuthUser, RequestTx, TxGuard};

pub type AppSchema = Schema<QueryRoot, MutationRoot, EmptySubscription>;

pub fn get_user<'a>(ctx: &'a Context<'_>) -> &'a crate::models::user::Model {
    &ctx.data_unchecked::<AuthUser>().0
}

pub async fn get_tx<'a>(ctx: &Context<'a>) -> TxGuard<'a> {
    ctx.data_unchecked::<Arc<RequestTx>>().get().await.unwrap()
}

pub fn vec_map<T, U: From<T>>(a: Vec<T>) -> Vec<U> {
    a.into_iter().map(U::from).collect()
}

fn count_in_path(ctx: &Context<'_>, field: &str) -> usize {
    let mut count = 0;
    let mut node: Option<&QueryPathNode<'_>> = ctx.path_node.as_ref();

    while let Some(n) = node {
        if matches!(n.segment, QueryPathSegment::Name(name) if name == field) {
            count += 1;
        }
        node = n.parent;
    }

    count
}

fn coded(msg: &str, code: &str) -> Error {
    tracing::Span::current().record("error.type", code);
    Error::new(msg).extend_with(|_, c| c.set("code", code))
}

fn coded_with<T: Into<async_graphql::Value>>(msg: &str, code: &str, extra: (&str, T)) -> Error {
    Error::new(msg).extend_with(|_, c| {
        c.set("code", code);
        c.set(extra.0, extra.1);
    })
}

pub fn forbidden() -> Error {
    tracing::Span::current().record("error.type", "FORBIDDEN");
    tracing::warn!(error.type = "FORBIDDEN", "authorization denied");
    coded("Not authorized", "FORBIDDEN")
}

#[allow(clippy::needless_pass_by_value)]
pub fn db_err(err: impl Borrow<sea_orm::DbErr>) -> Error {
    let err = err.borrow();
    let span = tracing::Span::current();
    span.record("error.type", "DATABASE");
    span.record("otel.status_code", "ERROR");
    tracing::error!(exception.message = %err, error.type = "DATABASE", "database query failed");
    coded("Database error", "DATABASE")
}

pub fn integrity_err(entity: &str) -> Error {
    let span = tracing::Span::current();
    span.record("error.type", "INTEGRITY");
    span.record("otel.status_code", "ERROR");
    tracing::error!(error.type = "INTEGRITY", entity, "referenced entity missing");
    coded("Internal error", "INTEGRITY")
}
