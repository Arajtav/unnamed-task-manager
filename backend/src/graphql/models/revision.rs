use async_graphql::{ComplexObject, Context, Result, SimpleObject, dataloader::DataLoader};
use chrono::{DateTime, Utc};
use tracing::instrument;
use uuid::Uuid;

use crate::{
    graphql::{db_err, integrity_err, loaders, models::user::User},
    models,
};

#[derive(SimpleObject)]
#[graphql(complex)]
pub struct Revision {
    pub id: Uuid,
    pub content: String,
    pub updated_at: DateTime<Utc>,

    #[graphql(skip)]
    pub author: Option<Uuid>,
}

#[ComplexObject]
impl Revision {
    #[instrument(
        name = "Revision.author",
        skip_all,
        fields(
            target_user.id = self.author.map(tracing::field::display),
            error.type = tracing::field::Empty,
            otel.status_code = tracing::field::Empty,
        )
    )]
    async fn author(&self, ctx: &Context<'_>) -> Result<Option<User>> {
        let Some(author) = self.author else {
            return Ok(None);
        };

        let loader = ctx.data_unchecked::<DataLoader<loaders::UserById>>();
        let user = loader
            .load_one(author)
            .await
            .map_err(db_err)?
            .ok_or_else(|| integrity_err("user"))?;

        Ok(Some(User::from(user)))
    }
}

impl From<models::revision::Model> for Revision {
    fn from(value: models::revision::Model) -> Self {
        Self {
            id: value.id,
            author: value.user_id,
            content: value.description,
            updated_at: value.updated_at,
        }
    }
}
