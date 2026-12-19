use std::{collections::HashMap, sync::Arc};

use async_graphql::dataloader::Loader;
use sea_orm::{ColumnTrait, DbErr, EntityTrait, QueryFilter};
use tracing::instrument;

use crate::{RequestTx, models};

pub struct UserByEmail(pub Arc<RequestTx>);

impl Loader<String> for UserByEmail {
    type Value = models::user::Model;
    type Error = Arc<DbErr>;

    #[instrument(name = "UserByEmailLoader.load", skip_all, fields(
        db.response.returned_rows = tracing::field::Empty,
        loader.keys = keys.len(),
    ))]
    async fn load(&self, keys: &[String]) -> Result<HashMap<String, Self::Value>, Self::Error> {
        let tx = self.0.get().await.map_err(Arc::new)?;

        let rows = models::user::Entity::find()
            .find_also_related(models::email::Entity)
            .filter(models::email::Column::Email.is_in(keys))
            .all(&*tx)
            .await
            .map_err(Arc::new)?;

        tracing::Span::current().record("db.response.returned_rows", rows.len());

        Ok(rows
            .into_iter()
            .filter_map(|(user, email)| email.map(|e| (e.email, user)))
            .collect())
    }
}
