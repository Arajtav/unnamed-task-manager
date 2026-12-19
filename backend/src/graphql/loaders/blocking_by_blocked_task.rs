use std::{collections::HashMap, sync::Arc};

use async_graphql::dataloader::Loader;
use sea_orm::{ColumnTrait, DbErr, EntityTrait, QueryFilter};
use tracing::instrument;

use crate::{RequestTx, models};

pub struct BlockingByBlockedTask(pub Arc<RequestTx>);

impl Loader<i32> for BlockingByBlockedTask {
    type Value = Vec<models::task::Model>;
    type Error = Arc<DbErr>;

    #[instrument(name = "BlockingByBlockedTask.load", skip_all, fields(
        db.response.returned_rows = tracing::field::Empty,
        loader.keys = keys.len(),
    ))]
    async fn load(&self, keys: &[i32]) -> Result<HashMap<i32, Self::Value>, Self::Error> {
        let tx = self.0.get().await.map_err(Arc::new)?;

        let links = models::task_block::Entity::find()
            .filter(models::task_block::Column::Blocked.is_in(keys))
            .all(&*tx)
            .await
            .map_err(Arc::new)?;

        if links.is_empty() {
            return Ok(HashMap::new());
        }

        let tasks: HashMap<_, _> = models::task::Entity::find()
            .filter(models::task::Column::Id.is_in(links.iter().map(|l| l.blocking)))
            .all(&*tx)
            .await
            .map_err(Arc::new)?
            .into_iter()
            .map(|t| (t.id, t))
            .collect();

        tracing::Span::current().record("db.response.returned_rows", tasks.len());

        let mut map: HashMap<_, Vec<_>> = HashMap::new();
        for link in links {
            if let Some(task) = tasks.get(&link.blocking) {
                map.entry(link.blocked).or_default().push(task.clone());
            }
        }
        Ok(map)
    }
}
