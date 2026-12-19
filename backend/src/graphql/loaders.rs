mod macros;
use macros::{by_key_loader, grouped_loader, loader_registry};
use std::collections::HashMap;
use tracing::Instrument;
use uuid::Uuid;

pub fn spawn_in_span<F>(fut: F) -> tokio::task::JoinHandle<()>
where
    F: Future<Output = ()> + Send + 'static,
{
    tokio::spawn(fut.in_current_span())
}

by_key_loader!(TaskById, "TaskByIdLoader.load", i32, task, Id, id);
by_key_loader!(UserById, "UserByIdLoader.load", Uuid, user, Id, id);
by_key_loader!(BoardById, "BoardByIdLoader.load", i32, board, Id, id);
by_key_loader!(
    TimeEntriesById,
    "TimeEntriesByIdLoader.load",
    i32,
    time_tracking,
    Id,
    id
);

grouped_loader!(
    EmailsByUser,
    "EmailsByUserLoader.load",
    Uuid,
    email,
    UserId,
    user_id
);
grouped_loader!(
    TasksByBoard,
    "TasksByBoardLoader.load",
    i32,
    task,
    BoardId,
    board_id
);
grouped_loader!(
    AccessByBoard,
    "AccessByBoardLoader.load",
    i32,
    board_access,
    BoardId,
    board_id
);
grouped_loader!(
    TaskStatusByBoard,
    "TaskStatusByBoardLoader.load",
    i32,
    board_task_status,
    BoardId,
    board_id,
    order_asc = Priority
);
grouped_loader!(
    TimeEntriesByTask,
    "TimeEntriesByTaskLoader.load",
    i32,
    time_tracking,
    TaskId,
    task_id
);
grouped_loader!(
    LabelsByTask,
    "LabelsByTaskLoader.load",
    i32,
    task_label,
    TaskId,
    task_id
);
grouped_loader!(
    AssigneesByTask,
    "AssigneesByTaskLoader.load",
    i32,
    task_assignee,
    TaskId,
    task_id
);
grouped_loader!(
    RevisionsByTask,
    "RevisionsByTaskLoader.load",
    i32,
    revision,
    TaskId,
    task_id,
    order_desc = UpdatedAt
);

mod blocked_by_blocking_tasks;
mod blocking_by_blocked_task;
mod user_by_email;
pub use blocked_by_blocking_tasks::BlockedByBlockingTask;
pub use blocking_by_blocked_task::BlockingByBlockedTask;
pub use user_by_email::UserByEmail;

loader_registry!(
    TaskById,
    UserById,
    BoardById,
    TimeEntriesById,
    UserByEmail,
    EmailsByUser,
    TasksByBoard,
    AccessByBoard,
    TaskStatusByBoard,
    TimeEntriesByTask,
    LabelsByTask,
    AssigneesByTask,
    RevisionsByTask,
    BlockedByBlockingTask,
    BlockingByBlockedTask,
);
