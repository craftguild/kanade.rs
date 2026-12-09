use crate::{
    domain::{Error, Snapshot, Transition},
    graphql::{Fields, Types},
};
use chigiri::FieldContext;

impl generated::ReceiverResolver<(), Types, Error> for Fields {
    async fn recording_locked<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a Snapshot,
    ) -> Result<bool, Error> {
        Ok(parent.recording_locked)
    }
    async fn suspension_reason<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a Snapshot,
    ) -> Result<Option<String>, Error> {
        Ok(parent.suspension_reason.clone())
    }

    async fn revision<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a Snapshot,
    ) -> Result<i32, Error> {
        Ok(parent.revision)
    }
    async fn controller<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a Snapshot,
    ) -> Result<bool, Error> {
        Ok(parent.controller)
    }
    async fn subscriber_count<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a Snapshot,
    ) -> Result<i32, Error> {
        Ok(parent.subscriber_count as i32)
    }
    async fn tuning_min_hz<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a Snapshot,
    ) -> Result<i32, Error> {
        Ok(parent.tuning_min_hz as i32)
    }
    async fn tuning_max_hz<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a Snapshot,
    ) -> Result<i32, Error> {
        Ok(parent.tuning_max_hz as i32)
    }
    async fn capabilities<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a Snapshot,
    ) -> Result<crate::domain::Capabilities, Error> {
        Ok(parent.capabilities.clone())
    }
    async fn tuner<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a Snapshot,
    ) -> Result<String, Error> {
        Ok(parent.tuner.clone())
    }
    async fn supports_hf<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a Snapshot,
    ) -> Result<bool, Error> {
        Ok(parent.supports_hf)
    }
    async fn stream_id<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a Snapshot,
    ) -> Result<String, Error> {
        Ok(parent.stream_id.clone())
    }
    async fn state<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a Snapshot,
    ) -> Result<String, Error> {
        Ok(parent.state.name().into())
    }
    async fn generation<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a Snapshot,
    ) -> Result<i32, Error> {
        Ok(parent.generation as i32)
    }
    async fn center_hz<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a Snapshot,
    ) -> Result<i32, Error> {
        Ok(parent.rf.center_hz as i32)
    }
    async fn sample_rate_hz<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a Snapshot,
    ) -> Result<i32, Error> {
        Ok(parent.rf.sample_rate_hz as i32)
    }
    async fn gain_db<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a Snapshot,
    ) -> Result<Option<f64>, Error> {
        Ok(parent.rf.gain_db)
    }
    async fn ppm<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a Snapshot,
    ) -> Result<i32, Error> {
        Ok(parent.rf.ppm)
    }
    async fn error<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a Snapshot,
    ) -> Result<Option<String>, Error> {
        Ok(parent.error.clone())
    }
    async fn received_bytes<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a Snapshot,
    ) -> Result<f64, Error> {
        Ok(parent.received_bytes as f64)
    }
    async fn dropped_blocks<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a Snapshot,
    ) -> Result<f64, Error> {
        Ok(parent.dropped_blocks as f64)
    }
    async fn history<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a Snapshot,
    ) -> Result<Vec<Transition>, Error> {
        Ok(parent.history.iter().cloned().collect())
    }
}

impl generated::TransitionResolver<(), Types, Error> for Fields {
    async fn id<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a Transition,
    ) -> Result<i32, Error> {
        Ok(parent.id)
    }
    async fn from<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a Transition,
    ) -> Result<Option<String>, Error> {
        Ok(parent.from.clone())
    }
    async fn to<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a Transition,
    ) -> Result<String, Error> {
        Ok(parent.to.clone())
    }
    async fn at<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a Transition,
    ) -> Result<String, Error> {
        Ok(parent.at.clone())
    }
    async fn reason<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a Transition,
    ) -> Result<String, Error> {
        Ok(parent.reason.clone())
    }
}
