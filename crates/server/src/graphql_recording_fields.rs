use crate::{
    domain::Error,
    graphql::{Fields, Types},
};
use chigiri::FieldContext;
fn timestamp(value: i64) -> String {
    chrono::DateTime::from_timestamp_millis(value)
        .map(|v| v.to_rfc3339())
        .unwrap_or_default()
}
impl generated::RecordingScheduleResolver<(), Types, Error> for Fields {
    async fn id<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a kanade_recording::Schedule,
    ) -> Result<String, Error> {
        Ok(parent.id.clone())
    }
    async fn name<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a kanade_recording::Schedule,
    ) -> Result<String, Error> {
        Ok(parent.name.clone())
    }
    async fn device_name<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a kanade_recording::Schedule,
    ) -> Result<String, Error> {
        Ok(parent.input.request.device_name.clone())
    }
    async fn revision<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a kanade_recording::Schedule,
    ) -> Result<i32, Error> {
        Ok(parent.revision)
    }
    async fn status<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a kanade_recording::Schedule,
    ) -> Result<String, Error> {
        Ok(parent.status.clone())
    }
    async fn configuration<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a kanade_recording::Schedule,
    ) -> Result<String, Error> {
        serde_json::to_string(&parent.input).map_err(crate::recordings::error)
    }
    async fn next_start_at<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a kanade_recording::Schedule,
    ) -> Result<Option<String>, Error> {
        if parent.status != "enabled" {
            return Ok(None);
        }
        Ok(self.0.recorder()?.next_start_at(&parent.id).map(timestamp))
    }
    async fn last_ended_at<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a kanade_recording::Schedule,
    ) -> Result<Option<String>, Error> {
        Ok(parent.last_ended_at.map(timestamp))
    }
    async fn recording<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a kanade_recording::Schedule,
    ) -> Result<bool, Error> {
        Ok(parent.recording)
    }
    async fn checked_until<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a kanade_recording::Schedule,
    ) -> Result<String, Error> {
        Ok(timestamp(parent.checked_until))
    }
    async fn error<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a kanade_recording::Schedule,
    ) -> Result<Option<String>, Error> {
        Ok(parent.error.clone())
    }
}
impl generated::RecordingRunResolver<(), Types, Error> for Fields {
    async fn client_request_id<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a kanade_recording::Run,
    ) -> Result<Option<String>, Error> {
        Ok(parent.client_request_id.clone())
    }
    async fn device_name<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a kanade_recording::Run,
    ) -> Result<String, Error> {
        Ok(parent.request.device_name.clone())
    }
    async fn id<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a kanade_recording::Run,
    ) -> Result<String, Error> {
        Ok(parent.id.clone())
    }
    async fn device_id<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a kanade_recording::Run,
    ) -> Result<String, Error> {
        Ok(parent.request.device_id.clone())
    }
    async fn frequency<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a kanade_recording::Run,
    ) -> Result<i32, Error> {
        Ok(parent.request.tuning.frequency as i32)
    }
    async fn state<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a kanade_recording::Run,
    ) -> Result<String, Error> {
        Ok(parent.state.clone())
    }
    async fn planned_end<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a kanade_recording::Run,
    ) -> Result<Option<String>, Error> {
        Ok(parent.planned_end.map(timestamp))
    }
    async fn schedule_name<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a kanade_recording::Run,
    ) -> Result<Option<String>, Error> {
        Ok(parent.schedule_name.clone())
    }
    async fn error<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a kanade_recording::Run,
    ) -> Result<Option<String>, Error> {
        Ok(parent.error.clone())
    }
}
