use async_graphql::{ComplexObject, Context, Result, SimpleObject};
use chrono::{DateTime, Utc};
use sea_orm::EntityTrait;
use tracing::instrument;
use uuid::Uuid;

use crate::{
    graphql::{
        db_err, get_db,
        guards::{Role, TaskGuardAllowNone},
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
        let db = get_db(ctx);

        let Some(task_id) = self.task_id else {
            return Ok(None);
        };
        tracing::Span::current().record("task.id", tracing::field::display(task_id));

        let task = models::task::Entity::find_by_id(task_id)
            .require_one(db)
            .await
            .map_err(db_err)?;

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
        let db = get_db(ctx);

        let Some(user_id) = self.user_id else {
            return Ok(None);
        };
        tracing::Span::current().record("target_user.id", tracing::field::display(user_id));

        let user = models::user::Entity::find_by_id(user_id)
            .require_one(db)
            .await
            .map_err(db_err)?;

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
