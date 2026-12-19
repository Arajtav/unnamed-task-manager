use async_graphql::{ComplexObject, Context, Result, SimpleObject, dataloader::DataLoader};
use chrono::{DateTime, Utc};
use tracing::instrument;

use crate::{
    graphql::{
        coded, count_in_path, db_err,
        guards::{BoardGuard, Role},
        loaders,
        models::{board_access::BoardAccess, board_task_status::BoardTaskStatus, task::Task},
        vec_map,
    },
    models,
};

const MAX_BOARD_HOPS: usize = 1;

#[derive(SimpleObject)]
#[graphql(complex)]
pub struct Board {
    id: i32,
    name: String,
    created_at: DateTime<Utc>,
    archived_at: Option<DateTime<Utc>>,
}

impl From<models::board::Model> for Board {
    fn from(board: models::board::Model) -> Self {
        Self {
            id: board.id,
            name: board.name,
            created_at: board.created_at,
            archived_at: board.archived_at,
        }
    }
}

#[ComplexObject]
impl Board {
    #[instrument(
        name = "Board.tasks",
        skip_all,
        fields(
            board.id = self.id,
            db.response.returned_rows = tracing::field::Empty,
            error.type = tracing::field::Empty,
            otel.status_code = tracing::field::Empty,
        )
    )]
    #[graphql(guard = "BoardGuard(Role::Normal, self.id)")]
    async fn tasks(&self, ctx: &Context<'_>) -> Result<Vec<Task>> {
        if count_in_path(ctx, "tasks") > MAX_BOARD_HOPS {
            return Err(coded("Too many nested boards", "BOARD_NESTING_LIMIT"));
        }

        let loader = ctx.data_unchecked::<DataLoader<loaders::TasksByBoard>>();
        let tasks = loader
            .load_one(self.id)
            .await
            .map_err(db_err)?
            .unwrap_or_default();

        tracing::Span::current().record("db.response.returned_rows", tasks.len());

        Ok(vec_map(tasks))
    }

    #[instrument(
        name = "Board.access",
        skip_all,
        fields(
            board.id = self.id,
            db.response.returned_rows = tracing::field::Empty,
            error.type = tracing::field::Empty,
            otel.status_code = tracing::field::Empty,
        )
    )]
    #[graphql(guard = "BoardGuard(Role::Normal, self.id)")]
    async fn access(&self, ctx: &Context<'_>) -> Result<Vec<BoardAccess>> {
        let loader = ctx.data_unchecked::<DataLoader<loaders::AccessByBoard>>();
        let access = loader
            .load_one(self.id)
            .await
            .map_err(db_err)?
            .unwrap_or_default();

        tracing::Span::current().record("db.response.returned_rows", access.len());

        Ok(vec_map(access))
    }

    #[instrument(
        name = "Board.task_status",
        skip_all,
        fields(
            board.id = self.id,
            db.response.returned_rows = tracing::field::Empty,
            error.type = tracing::field::Empty,
            otel.status_code = tracing::field::Empty,
        )
    )]
    #[graphql(guard = "BoardGuard(Role::Normal, self.id)")]
    async fn task_status(&self, ctx: &Context<'_>) -> Result<Vec<BoardTaskStatus>> {
        let loader = ctx.data_unchecked::<DataLoader<loaders::TaskStatusByBoard>>();
        let task_status = loader
            .load_one(self.id)
            .await
            .map_err(db_err)?
            .unwrap_or_default();

        tracing::Span::current().record("db.response.returned_rows", task_status.len());

        Ok(vec_map(task_status))
    }
}
