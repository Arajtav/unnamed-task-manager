use async_graphql::{Context, Guard, Result};
use sea_orm::{EntityTrait, QuerySelect};
use strum::Display;
use tracing::instrument;
use uuid::Uuid;

use crate::{
    graphql::{coded, db_err, forbidden, get_db, get_user},
    models,
};

#[derive(Eq, PartialEq, Copy, Clone, Display, PartialOrd, Ord)]
#[strum(serialize_all = "snake_case")]
pub enum Role {
    Normal,
    Moderator,
    Admin,
}

async fn board_role(ctx: &Context<'_>, board_id: i32) -> Result<Option<Role>> {
    let user = get_user(ctx);
    if user.is_admin {
        return Ok(Some(Role::Admin));
    }

    Ok(
        models::board_access::Entity::find_by_id((board_id, user.id))
            .one(get_db(ctx))
            .await
            .map_err(db_err)?
            .map(|a| {
                if a.is_moderator {
                    Role::Moderator
                } else {
                    Role::Normal
                }
            }),
    )
}

async fn ensure_board_active(ctx: &Context<'_>, board_id: i32) -> Result<()> {
    let board = models::board::Entity::find_by_id(board_id)
        .one(get_db(ctx))
        .await
        .map_err(db_err)?;

    match board {
        Some(b) if b.archived_at.is_some() => Err(coded("Board archived", "BOARD_ARCHIVED")),
        _ => Ok(()),
    }
}

pub async fn viewer_role(ctx: &Context<'_>, board_id: i32) -> Result<Role> {
    board_role(ctx, board_id).await?.ok_or_else(forbidden)
}

fn require(role: Option<Role>, needed: Role) -> Result<Role> {
    match role {
        Some(r) if r >= needed => Ok(r),
        _ => Err(forbidden()),
    }
}

pub struct ActiveBoardGuard(pub Role, pub i32);
impl Guard for ActiveBoardGuard {
    #[instrument(
        name = "guard.active_board",
        skip_all,
        fields(
            board.id = self.1,
            guard.role = %self.0,
            user.id = tracing::field::Empty,
            error.type = tracing::field::Empty,
            otel.status_code = tracing::field::Empty,
        )
    )]
    async fn check(&self, ctx: &Context<'_>) -> Result<()> {
        tracing::Span::current().record("user.id", tracing::field::display(get_user(ctx).id));
        require(board_role(ctx, self.1).await?, self.0)?;
        ensure_board_active(ctx, self.1).await
    }
}

pub struct BoardGuard(pub Role, pub i32);
impl Guard for BoardGuard {
    #[instrument(
        name = "guard.board",
        skip_all,
        fields(
            board.id = self.1,
            guard.role = %self.0,
            user.id = tracing::field::Empty,
            error.type = tracing::field::Empty,
            otel.status_code = tracing::field::Empty,
        )
    )]
    async fn check(&self, ctx: &Context<'_>) -> Result<()> {
        tracing::Span::current().record("user.id", tracing::field::display(get_user(ctx).id));
        require(board_role(ctx, self.1).await?, self.0).map(|_| ())
    }
}

pub struct TaskGuard(pub Role, pub i32);
impl Guard for TaskGuard {
    #[instrument(
        name = "guard.task",
        skip_all,
        fields(
            task.id = self.1,
            guard.role = %self.0,
            user.id = tracing::field::Empty,
            error.type = tracing::field::Empty,
            otel.status_code = tracing::field::Empty,
        )
    )]
    async fn check(&self, ctx: &Context<'_>) -> Result<()> {
        let user = get_user(ctx);
        tracing::Span::current().record("user.id", tracing::field::display(user.id));

        if user.is_admin {
            return Ok(());
        }

        let board_id = models::task::Entity::find_by_id(self.1)
            .select_only()
            .column(models::task::Column::BoardId)
            .into_tuple::<i32>()
            .one(get_db(ctx))
            .await
            .map_err(db_err)?;

        match board_id {
            Some(board_id) => require(board_role(ctx, board_id).await?, self.0).map(|_| ()),
            None => Err(forbidden()),
        }
    }
}

pub struct TaskGuardAllowNone(pub Role, pub Option<i32>);
impl Guard for TaskGuardAllowNone {
    async fn check(&self, ctx: &Context<'_>) -> Result<()> {
        match self.1 {
            Some(task_id) => TaskGuard(self.0, task_id).check(ctx).await,
            None => Ok(()),
        }
    }
}

pub struct SelfOrAdminGuard(pub Uuid);
impl Guard for SelfOrAdminGuard {
    #[instrument(
        name = "guard.self_or_admin",
        skip_all,
        fields(
            target_user.id = %self.0,
            user.id = tracing::field::Empty,
            error.type = tracing::field::Empty,
            otel.status_code = tracing::field::Empty,
        )
    )]
    async fn check(&self, ctx: &Context<'_>) -> Result<()> {
        let user = get_user(ctx);
        tracing::Span::current().record("user.id", tracing::field::display(user.id));

        if user.is_admin || user.id == self.0 {
            Ok(())
        } else {
            Err(forbidden())
        }
    }
}

pub struct AdminGuard;
impl Guard for AdminGuard {
    #[instrument(
        name = "guard.admin",
        skip_all,
        fields(
            user.id = tracing::field::Empty,
            error.type = tracing::field::Empty,
            otel.status_code = tracing::field::Empty,
        )
    )]
    async fn check(&self, ctx: &Context<'_>) -> Result<()> {
        let user = get_user(ctx);
        tracing::Span::current().record("user.id", tracing::field::display(user.id));

        if user.is_admin {
            Ok(())
        } else {
            Err(forbidden())
        }
    }
}

pub struct TimeEntryGuard(pub i32);
impl Guard for TimeEntryGuard {
    #[instrument(
        name = "guard.time_entry",
        skip_all,
        fields(
            entry.id = self.0,
            user.id = tracing::field::Empty,
            error.type = tracing::field::Empty,
            otel.status_code = tracing::field::Empty,
        )
    )]
    async fn check(&self, ctx: &Context<'_>) -> Result<()> {
        let user = get_user(ctx);
        tracing::Span::current().record("user.id", tracing::field::display(user.id));

        let entry = models::time_tracking::Entity::find_by_id(self.0)
            .one(get_db(ctx))
            .await
            .map_err(db_err)?;

        match entry {
            Some(e) if e.user_id != Some(user.id) => Err(forbidden()),
            _ => Ok(()),
        }
    }
}

pub struct ActiveTaskGuard(pub Role, pub i32, pub bool);

impl Guard for ActiveTaskGuard {
    #[instrument(
        name = "guard.active_task",
        skip_all,
        fields(
            task.id = self.1,
            guard.role = %self.0,
            guard.archived_ok = self.2,
            user.id = tracing::field::Empty,
            error.type = tracing::field::Empty,
            otel.status_code = tracing::field::Empty,
        )
    )]
    async fn check(&self, ctx: &Context<'_>) -> Result<()> {
        let user = get_user(ctx);
        tracing::Span::current().record("user.id", tracing::field::display(user.id));

        if user.is_admin {
            return Ok(());
        }

        let task = models::task::Entity::find_by_id(self.1)
            .one(get_db(ctx))
            .await
            .map_err(db_err)?;

        let Some(task) = task else {
            return Err(forbidden());
        };

        let role = require(board_role(ctx, task.board_id).await?, self.0)?;
        ensure_board_active(ctx, task.board_id).await?;

        if task.archived_at.is_some() && !self.2 && role < Role::Moderator {
            return Err(coded("Task archived", "TASK_ARCHIVED"));
        }

        Ok(())
    }
}
