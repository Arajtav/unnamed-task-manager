use std::cmp::{max, min};

use async_graphql::{Context, Object, Result};
use chrono::{DateTime, Datelike, Duration, Months, NaiveDate, TimeZone, Utc, Weekday};
use chrono_tz::Tz;
use sea_orm::{ColumnTrait, Condition, EntityTrait, QueryFilter, QuerySelect, QueryTrait};
use tracing::instrument;
use uuid::Uuid;

use crate::{
    graphql::{
        coded, db_err, forbidden, get_db, get_user,
        models::{
            board::Board,
            task::Task,
            time_series::{TimeEntry, TimeEntryValue, TimeResolution, TimeSeries},
            time_tracking_entry::TimeTrackingEntry,
            user::User,
        },
        vec_map,
    },
    models,
};

#[derive(Default)]
pub struct QueryRoot;

#[Object]
impl QueryRoot {
    #[instrument(
        name = "Query.me",
        skip_all,
        fields(
            error.type = tracing::field::Empty,
            otel.status_code = tracing::field::Empty,
        )
    )]
    async fn me(&self, ctx: &Context<'_>) -> User {
        let user = get_user(ctx);

        User::from(user.clone())
    }

    #[instrument(
        name = "Query.users",
        skip_all,
        fields(
            error.type = tracing::field::Empty,
            otel.status_code = tracing::field::Empty,
        )
    )]
    async fn users(&self, ctx: &Context<'_>) -> Result<Vec<User>> {
        let db = get_db(ctx);
        let users = models::user::Entity::find().all(db).await.map_err(db_err)?;

        Ok(vec_map(users))
    }

    #[instrument(
        name = "Query.boards",
        skip_all,
        fields(
            filter.by_name = name.is_some(),
            error.type = tracing::field::Empty,
            otel.status_code = tracing::field::Empty,
        )
    )]
    async fn boards(
        &self,
        ctx: &Context<'_>,
        #[graphql(default)] name: Option<String>,
    ) -> Result<Vec<Board>> {
        let db = get_db(ctx);
        let user = get_user(ctx);

        let mut query = models::board::Entity::find();

        if !user.is_admin {
            query = query.filter(
                models::board::Column::Id.in_subquery(
                    models::board_access::Entity::find()
                        .select_only()
                        .column(models::board_access::Column::BoardId)
                        .filter(models::board_access::Column::UserId.eq(user.id))
                        .into_query(),
                ),
            );
        }

        if let Some(name) = name {
            query = query.filter(models::board::Column::Name.contains(name));
        }

        let boards = query.all(db).await.map_err(db_err)?;

        Ok(vec_map(boards))
    }

    #[instrument(
        name = "Query.board",
        skip_all,
        fields(
            board.id = id,
            error.type = tracing::field::Empty,
            otel.status_code = tracing::field::Empty,
        )
    )]
    async fn board(&self, ctx: &Context<'_>, id: i32) -> Result<Option<Board>> {
        let db = get_db(ctx);
        let user = get_user(ctx);

        if !user.is_admin {
            models::board_access::Entity::find_by_id((id, user.id))
                .one(db)
                .await
                .map_err(db_err)?
                .ok_or_else(forbidden)?;
        }

        let board = models::board::Entity::find_by_id(id)
            .one(db)
            .await
            .map_err(db_err)?;

        Ok(board.map(Board::from))
    }

    #[instrument(
        name = "Query.task",
        skip_all,
        fields(
            task.id = id,
            error.type = tracing::field::Empty,
            otel.status_code = tracing::field::Empty,
        )
    )]
    async fn task(&self, ctx: &Context<'_>, id: i32) -> Result<Option<Task>> {
        let db = get_db(ctx);
        let user = get_user(ctx);

        let Some(task) = models::task::Entity::find_by_id(id)
            .one(db)
            .await
            .map_err(db_err)?
        else {
            return Ok(None);
        };

        if !user.is_admin {
            models::board_access::Entity::find_by_id((task.board_id, user.id))
                .one(db)
                .await
                .map_err(db_err)?
                .ok_or_else(forbidden)?;
        }

        Ok(Some(Task::from(task)))
    }

    #[instrument(
        name = "Query.time_entries",
        skip_all,
        fields(
            filter.from = from_date.map(tracing::field::display),
            filter.to = to_date.map(tracing::field::display),
            target_user.id = user_id.map(tracing::field::display),
            task.id = task_id,
            error.type = tracing::field::Empty,
            otel.status_code = tracing::field::Empty,
        )
    )]
    async fn time_entries(
        &self,
        ctx: &Context<'_>,
        #[graphql(default)] from_date: Option<DateTime<Utc>>,
        #[graphql(default)] to_date: Option<DateTime<Utc>>,
        #[graphql(default)] user_id: Option<Uuid>,
        #[graphql(default)] task_id: Option<i32>,
    ) -> Result<Vec<TimeTrackingEntry>> {
        if let (Some(from), Some(to)) = (from_date, to_date)
            && from >= to
        {
            return Err(coded(
                "Start date must be earlier than end date",
                "INVALID_DATE_RANGE",
            ));
        }

        let db = get_db(ctx);
        let user = get_user(ctx);

        let mut query = models::time_tracking::Entity::find();

        if let Some(from_date) = from_date {
            query = query.filter(models::time_tracking::Column::FinishedAt.gte(from_date));
        }

        if let Some(to_date) = to_date {
            query = query.filter(models::time_tracking::Column::StartedAt.lte(to_date));
        }

        if !user.is_admin {
            let moderated_boards = models::board_access::Entity::find()
                .select_only()
                .column(models::board_access::Column::BoardId)
                .filter(models::board_access::Column::UserId.eq(user.id))
                .filter(models::board_access::Column::IsModerator.eq(true))
                .into_query();

            let moderated_tasks = models::task::Entity::find()
                .select_only()
                .column(models::task::Column::Id)
                .filter(models::task::Column::BoardId.in_subquery(moderated_boards))
                .into_query();

            query = query.filter(
                Condition::any()
                    .add(models::time_tracking::Column::UserId.eq(user.id))
                    .add(models::time_tracking::Column::TaskId.in_subquery(moderated_tasks)),
            );
        }

        if let Some(target_user_id) = user_id {
            query = query.filter(models::time_tracking::Column::UserId.eq(target_user_id));
        }

        if let Some(task_id) = task_id {
            query = query.filter(models::time_tracking::Column::TaskId.eq(task_id));
        }

        let entries = query.all(db).await.map_err(db_err)?;

        Ok(vec_map(entries))
    }

    #[instrument(
        name = "Query.time_summary",
        skip_all,
        fields(
            time.from = %from_date,
            time.to = %to_date,
            time.zone = timezone.as_deref(),
            time.resolution = ?resolution,
            error.type = tracing::field::Empty,
            otel.status_code = tracing::field::Empty,
        )
    )]
    async fn time_summary(
        &self,
        ctx: &Context<'_>,
        resolution: TimeResolution,
        from_date: DateTime<Utc>,
        to_date: DateTime<Utc>,
        timezone: Option<String>,
    ) -> Result<TimeSeries> {
        // I hate whoever invented time.
        if from_date >= to_date {
            return Err(coded(
                "Start date must be earlier than end date",
                "INVALID_DATE_RANGE",
            ));
        }

        fn local_midnight(tz: Tz, date: NaiveDate) -> DateTime<Utc> {
            let mut naive = date.and_hms_opt(0, 0, 0).unwrap();
            loop {
                if let Some(dt) = tz.from_local_datetime(&naive).earliest() {
                    return dt.with_timezone(&Utc);
                }
                naive += Duration::minutes(15);
            }
        }

        let db = get_db(ctx);
        let user = get_user(ctx);

        let tz = match timezone {
            None => Tz::UTC,
            Some(name) => name
                .parse()
                .map_err(|_| coded("Unknown timezone", "UNKNOWN_TZ"))?,
        };

        let local_from = from_date.with_timezone(&tz).date_naive();
        let first_day = match resolution {
            TimeResolution::Day => local_from,
            TimeResolution::Week => local_from.week(Weekday::Mon).first_day(),
            TimeResolution::Month => local_from.with_day(1).unwrap(),
        };

        let from_date = local_midnight(tz, first_day);

        let entries = models::time_tracking::Entity::find()
            .find_also_related(models::task::Entity)
            .filter(models::time_tracking::Column::UserId.eq(user.id))
            .filter(models::time_tracking::Column::StartedAt.lt(to_date))
            .filter(models::time_tracking::Column::FinishedAt.gt(from_date))
            .all(db)
            .await
            .map_err(db_err)?;

        let mut current = first_day;
        let mut values = Vec::new();

        loop {
            let start = local_midnight(tz, current);

            if start >= to_date {
                break;
            }

            values.push(TimeEntry {
                start,
                values: Vec::new(),
            });
            current = match resolution {
                TimeResolution::Day => current + Duration::days(1),
                TimeResolution::Week => current + Duration::weeks(1),
                TimeResolution::Month => current.checked_add_months(Months::new(1)).unwrap(),
            };
        }

        for (entry, task) in entries {
            let board_id = task.map(|t| t.board_id);

            let mut buckets = values.iter_mut().peekable();
            while let Some(bucket) = buckets.next() {
                let bucket_end = buckets.peek().map_or(to_date, |next| next.start);

                let overlap_start = max(entry.started_at, bucket.start);
                let overlap_end = min(entry.finished_at, bucket_end);

                if overlap_start < overlap_end {
                    let seconds = overlap_end
                        .signed_duration_since(overlap_start)
                        .num_seconds();

                    match bucket.values.iter_mut().find(|v| v.board_id == board_id) {
                        Some(v) => v.value += seconds,
                        None => bucket.values.push(TimeEntryValue {
                            board_id,
                            value: seconds,
                        }),
                    }
                }
            }
        }

        Ok(TimeSeries { resolution, values })
    }
}
