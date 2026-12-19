use async_graphql::{ComplexObject, Context, Result, SimpleObject, dataloader::DataLoader};
use tracing::instrument;
use uuid::Uuid;

use crate::{
    graphql::{db_err, integrity_err, loaders, models::user::User},
    models,
};

#[derive(SimpleObject)]
#[graphql(complex)]
pub struct BoardAccess {
    user_id: Uuid,
    is_moderator: bool,
}

#[ComplexObject]
impl BoardAccess {
    #[instrument(
        name = "BoardAccess.user",
        skip_all,
        fields(
            target_user.id = %self.user_id,
            error.type = tracing::field::Empty,
            otel.status_code = tracing::field::Empty,
        )
    )]
    async fn user(&self, ctx: &Context<'_>) -> Result<User> {
        let loader = ctx.data_unchecked::<DataLoader<loaders::UserById>>();
        let user = loader
            .load_one(self.user_id)
            .await
            .map_err(db_err)?
            .ok_or_else(|| integrity_err("user"))?;

        Ok(User::from(user))
    }
}

impl From<models::board_access::Model> for BoardAccess {
    fn from(access: models::board_access::Model) -> Self {
        Self {
            user_id: access.user_id,
            is_moderator: access.is_moderator,
        }
    }
}
