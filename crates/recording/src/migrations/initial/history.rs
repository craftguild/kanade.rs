use sea_orm::entity::prelude::*;
#[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
#[sea_orm(table_name = "recording_history")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i64,
    #[sea_orm(unique)]
    pub transition_id: String,
    pub schedule_id: Option<String>,
    pub run_id: Option<String>,
    pub output_id: Option<String>,
    pub from_state: Option<String>,
    pub to_state: String,
    pub at: i64,
    pub reason: String,
}
#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}
impl ActiveModelBehavior for ActiveModel {}
