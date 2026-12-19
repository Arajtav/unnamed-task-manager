use std::collections::HashMap;

use async_graphql::{ComplexObject, Context, Result, SimpleObject, dataloader::DataLoader};
use chrono::{DateTime, Utc};
use tracing::instrument;
use uuid::Uuid;

use crate::{
    graphql::{
        db_err,
        guards::{Role, TaskGuard},
        integrity_err, loaders,
        models::{board::Board, email::Email, revision::Revision, task_user_time::TaskUserTime},
        vec_map,
    },
    models,
};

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
        let loader = ctx.data_unchecked::<DataLoader<loaders::BoardById>>();
        let board = loader
            .load_one(self.board_id)
            .await
            .map_err(db_err)?
            .ok_or_else(|| integrity_err("board"))?;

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
        let loader = ctx.data_unchecked::<DataLoader<loaders::TimeEntriesByTask>>();

        let entries = loader
            .load_one(self.id)
            .await
            .map_err(db_err)?
            .unwrap_or_default();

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
    #[graphql(guard = "TaskGuard(Role::Normal, self.id)")]
    async fn blocking(&self, ctx: &Context<'_>) -> Result<Vec<Task>> {
        let loader = ctx.data_unchecked::<DataLoader<loaders::BlockedByBlockingTask>>();
        let tasks = loader
            .load_one(self.id)
            .await
            .map_err(db_err)?
            .unwrap_or_default();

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
    #[graphql(guard = "TaskGuard(Role::Normal, self.id)")]
    async fn blocked_by(&self, ctx: &Context<'_>) -> Result<Vec<Task>> {
        let loader = ctx.data_unchecked::<DataLoader<loaders::BlockingByBlockedTask>>();
        let tasks = loader
            .load_one(self.id)
            .await
            .map_err(db_err)?
            .unwrap_or_default();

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
        let loader = ctx.data_unchecked::<DataLoader<loaders::LabelsByTask>>();
        let labels = loader
            .load_one(self.id)
            .await
            .map_err(db_err)?
            .unwrap_or_default();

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
        let loader = ctx.data_unchecked::<DataLoader<loaders::AssigneesByTask>>();
        let assignees = loader
            .load_one(self.id)
            .await
            .map_err(db_err)?
            .unwrap_or_default();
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
    #[graphql(
        guard = "TaskGuard(Role::Normal, self.id)",
        derived(
            owned,
            name = "description_preview",
            into = "String",
            with = "description_preview"
        )
    )]
    async fn description(&self, ctx: &Context<'_>) -> Result<Option<Revision>> {
        let loader = ctx.data_unchecked::<DataLoader<loaders::RevisionsByTask>>();
        let revisions = loader
            .load_one(self.id)
            .await
            .map_err(db_err)?
            .unwrap_or_default();

        Ok(revisions.into_iter().next().map(Revision::from))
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
    #[graphql(guard = "TaskGuard(Role::Moderator, self.id)")]
    async fn revisions(&self, ctx: &Context<'_>) -> Result<Vec<Revision>> {
        let loader = ctx.data_unchecked::<DataLoader<loaders::RevisionsByTask>>();
        let revisions = loader
            .load_one(self.id)
            .await
            .map_err(db_err)?
            .unwrap_or_default();

        Ok(vec_map(revisions))
    }
}

fn description_preview(value: Option<Revision>) -> String {
    value
        .map_or_default(|revision| revision.content)
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .take(2)
        .collect::<Vec<_>>()
        .join("\n")
}

impl From<models::task_label::Model> for String {
    fn from(label: models::task_label::Model) -> Self {
        label.name
    }
}
