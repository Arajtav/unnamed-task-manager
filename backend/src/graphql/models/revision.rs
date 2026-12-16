use async_graphql::{ComplexObject, Context, Result, SimpleObject};
use chrono::{DateTime, Utc};
use sea_orm::EntityTrait;
use tracing::instrument;
use uuid::Uuid;

use crate::{
    graphql::{db_err, get_db, models::user::User},
    models,
};

// Private.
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

        let db = get_db(ctx);

        let user = models::user::Entity::find_by_id(author)
            .require_one(db)
            .await
            .map_err(db_err)?;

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
