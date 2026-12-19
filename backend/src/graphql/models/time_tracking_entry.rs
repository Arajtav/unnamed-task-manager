use async_graphql::{ComplexObject, Context, Result, SimpleObject, dataloader::DataLoader};
use chrono::{DateTime, Utc};
use tracing::instrument;
use uuid::Uuid;

use crate::{
    graphql::{
        db_err,
        guards::{Role, TaskGuardAllowNone},
        integrity_err, loaders,
        models::{task::Task, user::User},
    },
    models,
};

#[derive(SimpleObject)]
#[graphql(complex)]
pub struct TimeTrackingEntry {
    id: i32,
    started_at: DateTime<Utc>,
    finished_at: DateTime<Utc>,
    description: String,

    #[graphql(skip)]
    task_id: Option<i32>,

    #[graphql(skip)]
    user_id: Option<Uuid>,
}

#[ComplexObject]
impl TimeTrackingEntry {
    #[instrument(
        name = "TimeTrackingEntry.task",
        skip_all,
        fields(
            entry.id = %self.id,
            task.id = tracing::field::Empty,
            error.type = tracing::field::Empty,
            otel.status_code = tracing::field::Empty,
        )
    )]
    #[graphql(guard = "TaskGuardAllowNone(Role::Normal, self.task_id)")]
    async fn task(&self, ctx: &Context<'_>) -> Result<Option<Task>> {
        let Some(task_id) = self.task_id else {
            return Ok(None);
        };
        tracing::Span::current().record("task.id", tracing::field::display(task_id));

        let loader = ctx.data_unchecked::<DataLoader<loaders::TaskById>>();
        let task = loader
            .load_one(task_id)
            .await
            .map_err(db_err)?
            .ok_or_else(|| integrity_err("task"))?;

        Ok(Some(Task::from(task)))
    }

    #[instrument(
        name = "TimeTrackingEntry.user",
        skip_all,
        fields(
            entry.id = %self.id,
            target_user.id = tracing::field::Empty,
            error.type = tracing::field::Empty,
            otel.status_code = tracing::field::Empty,
        )
    )]
    async fn user(&self, ctx: &Context<'_>) -> Result<Option<User>> {
        let Some(user_id) = self.user_id else {
            return Ok(None);
        };
        tracing::Span::current().record("target_user.id", tracing::field::display(user_id));

        let loader = ctx.data_unchecked::<DataLoader<loaders::UserById>>();
        let user = loader
            .load_one(user_id)
            .await
            .map_err(db_err)?
            .ok_or_else(|| integrity_err("user"))?;

        Ok(Some(User::from(user)))
    }
}

impl From<models::time_tracking::Model> for TimeTrackingEntry {
    fn from(tt: models::time_tracking::Model) -> Self {
        Self {
            id: tt.id,
            started_at: tt.started_at,
            finished_at: tt.finished_at,
            description: tt.description,
            task_id: tt.task_id,
            user_id: tt.user_id,
        }
    }
}
