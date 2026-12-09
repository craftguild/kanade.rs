use crate::{Error, Result, entities::meta, migrations::Migrator};
use sea_orm::{
    ActiveModelTrait, ConnectOptions, Database, DatabaseConnection, EntityTrait, Set,
    TransactionTrait,
};
use sea_orm_migration::MigratorTrait;
use std::{
    fs::{File, OpenOptions},
    path::{Path, PathBuf},
    sync::Arc,
};
mod history;
mod outputs;
mod runs;
mod schedules;

#[derive(Clone)]
pub struct Store(Arc<Inner>);
struct Inner {
    db: DatabaseConnection,
    root: PathBuf,
    timezone: String,
    _lock: File,
}
impl Store {
    pub async fn open(config: &Path, recordings: &Path) -> Result<Self> {
        std::fs::create_dir_all(config)?;
        std::fs::create_dir_all(recordings)?;
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(config.join("recording.lock"))?;
        lock.try_lock().map_err(|_| {
            Error("Another recording server is using this configuration directory".into())
        })?;
        let path = config.join("kanade.sqlite3");
        let mut options = ConnectOptions::new("sqlite://kanade.sqlite3?mode=rwc");
        options
            .map_sqlx_sqlite_opts(move |options| {
                options
                    .filename(&path)
                    .create_if_missing(true)
                    .foreign_keys(true)
            })
            .max_connections(1)
            .sqlx_logging(false);
        let db = Database::connect(options).await?;
        let migration = db.begin().await?;
        Migrator::up(&migration, None).await?;
        migration.commit().await?;
        let timezone = match meta::Entity::find_by_id("timezone").one(&db).await? {
            Some(value) => value.value,
            None => {
                let zone = jiff::Zoned::now()
                    .time_zone()
                    .iana_name()
                    .unwrap_or("UTC")
                    .to_string();
                meta::ActiveModel {
                    id: Set("timezone".into()),
                    value: Set(zone.clone()),
                }
                .insert(&db)
                .await?;
                zone
            }
        };
        let store = Self(Arc::new(Inner {
            db,
            root: recordings.canonicalize()?,
            timezone,
            _lock: lock,
        }));
        store.recover().await?;
        Ok(store)
    }
    pub fn timezone(&self) -> &str {
        &self.0.timezone
    }
    pub fn root(&self) -> &Path {
        &self.0.root
    }
}
pub(super) fn json<T: serde::Serialize>(value: &T) -> Result<serde_json::Value> {
    serde_json::to_value(value).map_err(|e| Error(e.to_string()))
}
pub(super) fn decode<T: serde::de::DeserializeOwned>(value: serde_json::Value) -> Result<T> {
    serde_json::from_value(value).map_err(|e| Error(e.to_string()))
}

#[cfg(test)]
#[path = "../tests/unit/store.rs"]
mod tests;
