use async_graphql::{ComplexObject, Context, Result, SimpleObject, dataloader::DataLoader};
use tracing::instrument;
use uuid::Uuid;

use crate::graphql::{db_err, integrity_err, loaders, models::user::User};

#[derive(SimpleObject)]
#[graphql(complex)]
pub struct TaskUserTime {
    #[graphql(skip)]
    pub user_id: Option<Uuid>,

    // In seconds, chrono::Duration is not supported.
    pub time: i64,
}

#[ComplexObject]
impl TaskUserTime {
    #[instrument(
        name = "TaskUserTime.user",
        skip_all,
        fields(
            target_user.id = self.user_id.map(tracing::field::display),
            error.type = tracing::field::Empty,
            otel.status_code = tracing::field::Empty,
        )
    )]
    pub async fn user(&self, ctx: &Context<'_>) -> Result<Option<User>> {
        let Some(user_id) = self.user_id else {
            return Ok(None);
        };

        let loader = ctx.data_unchecked::<DataLoader<loaders::UserById>>();
        let user = loader
            .load_one(user_id)
            .await
            .map_err(db_err)?
            .ok_or_else(|| integrity_err("user"))?;

        Ok(Some(User::from(user)))
    }
}
