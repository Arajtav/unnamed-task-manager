use async_graphql::{self, ComplexObject, Context, Result, SimpleObject, dataloader::DataLoader};
use tracing::instrument;

use crate::{
    graphql::{db_err, loaders, models::user::User},
    models,
};

#[derive(SimpleObject)]
#[graphql(complex)]
pub struct Email {
    pub email: String,
}

#[ComplexObject]
impl Email {
    #[instrument(
        name = "Email.user",
        skip_all,
        fields(
            error.type = tracing::field::Empty,
            otel.status_code = tracing::field::Empty,
        )
    )]
    async fn user(&self, ctx: &Context<'_>) -> Result<Option<User>> {
        let loader = ctx.data_unchecked::<DataLoader<loaders::UserByEmail>>();
        let user = loader.load_one(self.email.clone()).await.map_err(db_err)?;

        Ok(user.map(User::from))
    }
}

impl From<models::email::Model> for String {
    fn from(value: models::email::Model) -> Self {
        value.email
    }
}

impl From<models::task_assignee::Model> for Email {
    fn from(value: models::task_assignee::Model) -> Self {
        Self { email: value.email }
    }
}
