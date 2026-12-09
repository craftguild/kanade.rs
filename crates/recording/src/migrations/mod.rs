use sea_orm_migration::prelude::*;
mod initial;
mod m20261207_000001_recordings;
mod m20261208_000001_output_sample_rate;
pub struct Migrator;
#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![
            Box::new(m20261207_000001_recordings::Migration),
            Box::new(m20261208_000001_output_sample_rate::Migration),
        ]
    }
}

#[cfg(test)]
#[path = "../../tests/unit/migration.rs"]
mod tests;
