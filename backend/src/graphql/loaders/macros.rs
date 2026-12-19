pub trait MaybeKey<K> {
    fn into_key(self) -> Option<K>;
}

impl<K> MaybeKey<K> for K {
    fn into_key(self) -> Option<K> {
        Some(self)
    }
}

impl<K> MaybeKey<K> for Option<K> {
    fn into_key(self) -> Option<K> {
        self
    }
}

macro_rules! by_key_loader {
    ($name:ident, $span:literal, $key:ty, $entity:ident, $col:ident, $field:ident) => {
        pub struct $name(pub ::std::sync::Arc<crate::RequestTx>);

        impl ::async_graphql::dataloader::Loader<$key> for $name {
            type Value = crate::models::$entity::Model;
            type Error = ::std::sync::Arc<::sea_orm::DbErr>;

            #[rustfmt::skip] // There is a bug in fmt I think?
            #[::tracing::instrument(name = $span, skip_all, fields(
                db.response.returned_rows = ::tracing::field::Empty,
                loader.keys = keys.len(),
            ))]
            async fn load(
                &self,
                keys: &[$key],
            ) -> ::std::result::Result<HashMap<$key, Self::Value>, Self::Error> {
                use ::sea_orm::{ColumnTrait as _, EntityTrait as _, QueryFilter as _};

                let tx = self.0.get().await.map_err(::std::sync::Arc::new)?;

                let rows = crate::models::$entity::Entity::find()
                    .filter(crate::models::$entity::Column::$col.is_in(keys.iter().cloned()))
                    .all(&*tx)
                    .await
                    .map_err(::std::sync::Arc::new)?;

                ::tracing::Span::current().record("db.response.returned_rows", rows.len());

                Ok(rows.into_iter().map(|r| (r.$field.clone(), r)).collect())
            }
        }
    };
}

macro_rules! grouped_loader {
    (
        $name:ident, $span:literal, $key:ty, $entity:ident, $col:ident, $field:ident
        $(, order_desc = $desc:ident)?
        $(, order_asc = $asc:ident)?
    ) => {
        pub struct $name(pub ::std::sync::Arc<crate::RequestTx>);

        impl ::async_graphql::dataloader::Loader<$key> for $name {
            type Value = Vec<crate::models::$entity::Model>;
            type Error = ::std::sync::Arc<::sea_orm::DbErr>;

            #[::tracing::instrument(name = $span, skip_all, fields(
                db.response.returned_rows = ::tracing::field::Empty,
                loader.keys = keys.len(),
            ))]
            async fn load(
                &self,
                keys: &[$key],
            ) -> ::std::result::Result<HashMap<$key, Self::Value>, Self::Error> {
                #[allow(unused_imports)]
                use ::sea_orm::{ColumnTrait as _, EntityTrait as _, QueryFilter as _, QueryOrder as _};

                let tx = self.0.get().await.map_err(::std::sync::Arc::new)?;

                #[allow(unused_mut)]
                let mut query = crate::models::$entity::Entity::find()
                    .filter(crate::models::$entity::Column::$col.is_in(keys.iter().cloned()));
                $( query = query.order_by_desc(crate::models::$entity::Column::$desc); )?
                $( query = query.order_by_asc(crate::models::$entity::Column::$asc); )?

                let rows = query.all(&*tx).await.map_err(::std::sync::Arc::new)?;

                ::tracing::Span::current().record("db.response.returned_rows", rows.len());

                let mut map: HashMap<$key, Vec<_>> = HashMap::new();
                for row in rows {
                    if let Some(k) =
                        $crate::graphql::loaders::macros::MaybeKey::<$key>::into_key(row.$field.clone())
                    {
                        map.entry(k).or_default().push(row);
                    }
                }
                Ok(map)
            }
        }
    };
}

macro_rules! loader_registry {
    ($($loader:ident),+ $(,)?) => {
        pub fn register_loaders(
            request: ::async_graphql::Request,
            tx: &::std::sync::Arc<crate::RequestTx>,
        ) -> ::async_graphql::Request {
            request $(.data(::async_graphql::dataloader::DataLoader::new(
                $loader(tx.clone()),
                $crate::graphql::loaders::spawn_in_span,
            )))+
        }

        pub fn invalidate_loaders(ctx: &::async_graphql::extensions::ExtensionContext<'_>) {
            $( ctx.data_unchecked::<::async_graphql::dataloader::DataLoader<$loader>>().clear(); )+
        }
    };
}

pub(crate) use {by_key_loader, grouped_loader, loader_registry};
