use std::collections::HashMap;

use async_graphql::{ComplexObject, Context, Result, SimpleObject};
use chrono::{DateTime, Utc};
use sea_orm::{ColumnTrait, EntityTrait, QueryFilter, QueryOrder, QuerySelect, RelationTrait};
use tracing::instrument;
use uuid::Uuid;

use crate::{
    graphql::{
        db_err, forbidden, get_db, get_user,
        models::{board::Board, email::Email, revision::Revision, task_user_time::TaskUserTime},
        vec_map,
    },
    models,
};

// Private, must only be given to viewers with source board access.
#[derive(SimpleObject)]
#[graphql(complex)]
pub struct Task {
    id: i32,
    title: String,
    created_at: DateTime<Utc>,
    author: Email,
    status: String,
    archived_at: Option<DateTime<Utc>>,
    priority: i32,
    estimated_time: Option<u32>,

    #[graphql(skip)]
    board_id: i32,
}

impl From<models::task::Model> for Task {
    fn from(task: models::task::Model) -> Self {
        Self {
            board_id: task.board_id,
            id: task.id,
            title: task.title,
            created_at: task.created_at,
            author: Email { email: task.author },
            status: task.status,
            archived_at: task.archived_at,
            priority: task.priority,
            estimated_time: task.estimated_time,
        }
    }
}

#[ComplexObject]
impl Task {
    #[instrument(
        name = "Task.board",
        skip_all,
        fields(
            task.id = self.id,
            board.id = self.board_id,
            error.type = tracing::field::Empty,
            otel.status_code = tracing::field::Empty,
        )
    )]
    async fn board(&self, ctx: &Context<'_>) -> Result<Board> {
        let db = get_db(ctx);

        let board = models::board::Entity::find_by_id(self.board_id)
            .require_one(db)
            .await
            .map_err(db_err)?;

        Ok(Board::from(board))
    }

    #[instrument(
        name = "Task.time_logged",
        skip_all,
        fields(
            task.id = self.id,
            error.type = tracing::field::Empty,
            otel.status_code = tracing::field::Empty,
        )
    )]
    async fn time_logged(&self, ctx: &Context<'_>) -> Result<Vec<TaskUserTime>> {
        let db = get_db(ctx);

        let entries = models::time_tracking::Entity::find()
            .filter(models::time_tracking::Column::TaskId.eq(self.id))
            .all(db)
            .await
            .map_err(db_err)?;

        let mut user_times: HashMap<Option<Uuid>, i64> = HashMap::new();

        for entry in entries {
            *user_times.entry(entry.user_id).or_insert(0) += entry
                .finished_at
                .signed_duration_since(entry.started_at)
                .num_seconds();
        }

        let time_logged = user_times
            .into_iter()
            .map(|(user_id, time)| TaskUserTime { user_id, time })
            .collect();

        Ok(time_logged)
    }

    #[instrument(
        name = "Task.blocking",
        skip_all,
        fields(
            task.id = self.id,
            error.type = tracing::field::Empty,
            otel.status_code = tracing::field::Empty,
        )
    )]
    async fn blocking(&self, ctx: &Context<'_>) -> Result<Vec<Task>> {
        let db = get_db(ctx);

        let tasks = models::task::Entity::find()
            .join_rev(
                sea_orm::JoinType::InnerJoin,
                models::task_block::Relation::BlockedTask.def(),
            )
            .filter(models::task_block::Column::Blocking.eq(self.id))
            .all(db)
            .await
            .map_err(db_err)?;

        Ok(vec_map(tasks))
    }

    #[instrument(
        name = "Task.blocked_by",
        skip_all,
        fields(
            task.id = self.id,
            error.type = tracing::field::Empty,
            otel.status_code = tracing::field::Empty,
        )
    )]
    async fn blocked_by(&self, ctx: &Context<'_>) -> Result<Vec<Task>> {
        let db = get_db(ctx);

        let tasks = models::task::Entity::find()
            .join_rev(
                sea_orm::JoinType::InnerJoin,
                models::task_block::Relation::BlockingTask.def(),
            )
            .filter(models::task_block::Column::Blocked.eq(self.id))
            .all(db)
            .await
            .map_err(db_err)?;

        Ok(vec_map(tasks))
    }

    #[instrument(
        name = "Task.labels",
        skip_all,
        fields(
            task.id = self.id,
            error.type = tracing::field::Empty,
            otel.status_code = tracing::field::Empty,
        )
    )]
    async fn labels(&self, ctx: &Context<'_>) -> Result<Vec<String>> {
        let db = get_db(ctx);

        let labels = models::task_label::Entity::find()
            .filter(models::task_label::Column::TaskId.eq(self.id))
            .all(db)
            .await
            .map_err(db_err)?;

        Ok(vec_map(labels))
    }

    #[instrument(
        name = "Task.assignees",
        skip_all,
        fields(
            task.id = self.id,
            error.type = tracing::field::Empty,
            otel.status_code = tracing::field::Empty,
        )
    )]
    async fn assignees(&self, ctx: &Context<'_>) -> Result<Vec<Email>> {
        let db = get_db(ctx);

        let assignees = models::task_assignee::Entity::find()
            .filter(models::task_assignee::Column::TaskId.eq(self.id))
            .all(db)
            .await
            .map_err(db_err)?;

        Ok(vec_map(assignees))
    }

    #[instrument(
        name = "Task.description",
        skip_all,
        fields(
            task.id = self.id,
            error.type = tracing::field::Empty,
            otel.status_code = tracing::field::Empty,
        )
    )]
    async fn description(&self, ctx: &Context<'_>) -> Result<Option<Revision>> {
        let db = get_db(ctx);

        Ok(models::revision::Entity::find()
            .filter(models::revision::Column::TaskId.eq(self.id))
            .order_by_desc(models::revision::Column::UpdatedAt)
            .one(db)
            .await
            .map_err(db_err)?
            .map(Revision::from))
    }

    #[instrument(
        name = "Task.description_preview",
        skip_all,
        fields(
            task.id = self.id,
            error.type = tracing::field::Empty,
            otel.status_code = tracing::field::Empty,
        )
    )]
    async fn description_preview(&self, ctx: &Context<'_>) -> Result<String> {
        let db = get_db(ctx);

        Ok(models::revision::Entity::find()
            .filter(models::revision::Column::TaskId.eq(self.id))
            .order_by_desc(models::revision::Column::UpdatedAt)
            .one(db)
            .await
            .map_err(db_err)?
            .map_or_default(|t| t.description)
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .take(2)
            .collect::<Vec<&str>>()
            .join("\n"))
    }

    #[instrument(
        name = "Task.revisions",
        skip_all,
        fields(
            task.id = self.id,
            board.id = self.board_id,
            error.type = tracing::field::Empty,
            otel.status_code = tracing::field::Empty,
        )
    )]
    async fn revisions(&self, ctx: &Context<'_>) -> Result<Vec<Revision>> {
        let user = get_user(ctx);
        let db = get_db(ctx);

        if !user.is_admin {
            let access = models::board_access::Entity::find_by_id((self.board_id, user.id))
                .one(db)
                .await
                .map_err(db_err)?;

            if access.is_none_or(|access| !access.is_moderator) {
                return Err(forbidden());
            }
        }

        Ok(vec_map(
            models::revision::Entity::find()
                .filter(models::revision::Column::TaskId.eq(self.id))
                .order_by_desc(models::revision::Column::UpdatedAt)
                .all(db)
                .await
                .map_err(db_err)?,
        ))
    }
}

impl From<models::task_label::Model> for String {
    fn from(label: models::task_label::Model) -> Self {
        label.name
    }
}
