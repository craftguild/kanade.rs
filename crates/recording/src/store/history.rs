use crate::{Result, entities::history, id, now};
use sea_orm::{ActiveModelTrait, ConnectionTrait, Set};
pub(super) async fn append<C: ConnectionTrait>(
    db: &C,
    kind: &str,
    entity: &str,
    from: Option<&str>,
    to: &str,
    reason: &str,
) -> Result<()> {
    history::ActiveModel {
        transition_id: Set(id()),
        schedule_id: Set((kind == "schedule").then(|| entity.to_owned())),
        run_id: Set((kind == "run").then(|| entity.to_owned())),
        output_id: Set((kind == "output").then(|| entity.to_owned())),
        from_state: Set(from.map(str::to_owned)),
        to_state: Set(to.into()),
        at: Set(now()),
        reason: Set(reason.into()),
        ..Default::default()
    }
    .insert(db)
    .await?;
    tracing::info!(kind, entity, from, to, reason, "recording transition");
    Ok(())
}
