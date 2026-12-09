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
impl generated::RecordingFileResolver<(), Types, Error> for Fields {
    async fn error<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a kanade_recording::Recording,
    ) -> Result<Option<String>, Error> {
        Ok(parent.error.clone())
    }

    async fn id<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a kanade_recording::Recording,
    ) -> Result<String, Error> {
        Ok(parent.id.clone())
    }
    async fn run_id<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a kanade_recording::Recording,
    ) -> Result<String, Error> {
        Ok(parent.run_id.clone())
    }
    async fn started_at<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a kanade_recording::Recording,
    ) -> Result<String, Error> {
        Ok(timestamp(parent.started_at))
    }
    async fn frequency<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a kanade_recording::Recording,
    ) -> Result<i32, Error> {
        Ok(parent.frequency as i32)
    }
    async fn duration<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a kanade_recording::Recording,
    ) -> Result<f64, Error> {
        Ok(parent.duration)
    }
    async fn bytes<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a kanade_recording::Recording,
    ) -> Result<f64, Error> {
        Ok(parent.bytes as f64)
    }
    async fn device_name<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a kanade_recording::Recording,
    ) -> Result<String, Error> {
        Ok(parent.device_name.clone())
    }
    async fn schedule_name<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a kanade_recording::Recording,
    ) -> Result<Option<String>, Error> {
        Ok(parent.schedule_name.clone())
    }
    async fn format<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a kanade_recording::Recording,
    ) -> Result<kanade_recording::RecordingFormat, Error> {
        Ok(parent.format)
    }
    async fn state<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a kanade_recording::Recording,
    ) -> Result<String, Error> {
        Ok(parent.state.clone())
    }
}
impl generated::RecordingSchedulePageResolver<(), Types, Error> for Fields {
    async fn page<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a kanade_recording::Page<kanade_recording::Schedule>,
    ) -> Result<i32, Error> {
        Ok(parent.page as i32)
    }
    async fn total<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a kanade_recording::Page<kanade_recording::Schedule>,
    ) -> Result<i32, Error> {
        Ok(parent.total.min(i32::MAX as u64) as i32)
    }
    async fn items<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a kanade_recording::Page<kanade_recording::Schedule>,
    ) -> Result<Vec<kanade_recording::Schedule>, Error> {
        Ok(parent.items.clone())
    }
}
impl generated::RecordingFilePageResolver<(), Types, Error> for Fields {
    async fn page<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a kanade_recording::Page<kanade_recording::Recording>,
    ) -> Result<i32, Error> {
        Ok(parent.page as i32)
    }
    async fn total<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a kanade_recording::Page<kanade_recording::Recording>,
    ) -> Result<i32, Error> {
        Ok(parent.total.min(i32::MAX as u64) as i32)
    }
    async fn items<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a kanade_recording::Page<kanade_recording::Recording>,
    ) -> Result<Vec<kanade_recording::Recording>, Error> {
        Ok(parent.items.clone())
    }
}
impl generated::RecordingStatusResolver<(), Types, Error> for Fields {
    async fn schedule_warning<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a crate::recordings::Status,
    ) -> Result<Option<String>, Error> {
        Ok(parent.schedule_warning.clone())
    }

    async fn last_failure<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a crate::recordings::Status,
    ) -> Result<Option<kanade_recording::Run>, Error> {
        Ok(parent.last_failure.clone())
    }

    async fn revision<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a crate::recordings::Status,
    ) -> Result<i32, Error> {
        Ok(parent.revision)
    }
    async fn timezone<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a crate::recordings::Status,
    ) -> Result<String, Error> {
        Ok(parent.timezone.clone())
    }
    async fn active_runs<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a crate::recordings::Status,
    ) -> Result<Vec<kanade_recording::Run>, Error> {
        Ok(parent.active_runs.clone())
    }
}
