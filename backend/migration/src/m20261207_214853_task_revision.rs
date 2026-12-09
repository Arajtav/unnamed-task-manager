use sea_orm_migration::prelude::*;

pub struct Migration;

impl MigrationName for Migration {
    fn name(&self) -> &'static str {
        "m20261207_214853_task_revision"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(Revision::Table)
                    .col(ColumnDef::new(Revision::Id).uuid().not_null().primary_key())
                    .col(ColumnDef::new(Revision::TaskId).integer().not_null())
                    .col(ColumnDef::new(Revision::UserId).uuid().null())
                    .col(ColumnDef::new(Revision::Description).text().not_null())
                    .col(
                        ColumnDef::new(Revision::UpdatedAt)
                            .date_time()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk-revision-task")
                            .from(Revision::Table, Revision::TaskId)
                            .to(Task::Table, Task::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk-revision-user")
                            .from(Revision::Table, Revision::UserId)
                            .to(User::Table, User::Id)
                            .on_delete(ForeignKeyAction::SetNull),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx-revision-task-updated-at")
                    .table(Revision::Table)
                    .col(Revision::TaskId)
                    .col(Revision::UpdatedAt)
                    .to_owned(),
            )
            .await?;

        manager
            .execute(
                Query::insert()
                    .into_table(Revision::Table)
                    .columns([Revision::Id, Revision::TaskId, Revision::Description])
                    .select_from(
                        Query::select()
                            .expr(Func::cust("randomblob").arg(16))
                            .column(Task::Id)
                            .column(Task::Description)
                            .from(Task::Table)
                            .and_where(Expr::col(Task::Description).ne(""))
                            .to_owned(),
                    )
                    .unwrap()
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Task::Table)
                    .drop_column(Task::Description)
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Task::Table)
                    .add_column(
                        ColumnDef::new(Task::Description)
                            .text()
                            .not_null()
                            .default(""),
                    )
                    .to_owned(),
            )
            .await?;

        // Am too tired for this...
        manager
            .get_connection()
            .execute_unprepared(
                "UPDATE task
                 SET description = latest.description
                 FROM (
                     SELECT task_id, description, MAX(updated_at)
                     FROM revision
                     GROUP BY task_id
                 ) AS latest
                 WHERE latest.task_id = task.id",
            )
            .await?;

        manager
            .drop_table(Table::drop().table(Revision::Table).to_owned())
            .await?;

        Ok(())
    }
}

#[derive(DeriveIden)]
enum Task {
    Table,
    Id,
    Description,
}

#[derive(DeriveIden)]
enum Revision {
    Table,
    Id,
    TaskId,
    UserId,
    Description,
    UpdatedAt,
}

#[derive(DeriveIden)]
enum User {
    Table,
    Id,
}
