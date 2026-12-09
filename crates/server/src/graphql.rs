use crate::{
    domain::{Capabilities, Device, Error, Snapshot, Transition},
    session::Radio,
};
use chigiri::{FieldContext, SubscriptionSource};
use futures_util::StreamExt;
use tokio_stream::wrappers::WatchStream;

pub struct Types;
impl generated::SchemaTypes for Types {
    type RecordingFormat = kanade_recording::RecordingFormat;
    fn recording_format_from_graphql(
        value: generated::RecordingFormat,
    ) -> Result<Self::RecordingFormat, chigiri::EnumBindingError> {
        use generated::RecordingFormat as Wire;
        use kanade_recording::RecordingFormat as Domain;
        Ok(match value {
            Wire::Wav => Domain::Wav,
            Wire::Flac => Domain::Flac,
            Wire::Mp3 => Domain::Mp3,
            Wire::Iq => Domain::Iq,
        })
    }
    fn recording_format_to_graphql(
        value: &Self::RecordingFormat,
    ) -> Result<generated::RecordingFormat, chigiri::EnumBindingError> {
        use generated::RecordingFormat as Wire;
        use kanade_recording::RecordingFormat as Domain;
        Ok(match value {
            Domain::Wav => Wire::Wav,
            Domain::Flac => Wire::Flac,
            Domain::Mp3 => Wire::Mp3,
            Domain::Iq => Wire::Iq,
        })
    }
    type RecordingStatus = crate::recordings::Status;
    type RecordingSchedule = kanade_recording::Schedule;
    type RecordingRun = kanade_recording::Run;
    type RecordingFile = kanade_recording::Recording;
    type RecordingSchedulePage = kanade_recording::Page<kanade_recording::Schedule>;
    type RecordingFilePage = kanade_recording::Page<kanade_recording::Recording>;
    type Device = Device;
    type Receiver = Snapshot;
    type Transition = Transition;
    type SourceCapabilities = Capabilities;
}

#[derive(Clone)]
pub struct Fields(pub Radio);

pub fn endpoint(radio: Radio) -> Result<chigiri::Endpoint<()>, chigiri::EndpointBuildError> {
    let fields = Fields(radio);
    let resolvers = generated::Resolvers::<(), Types>::builder(|error: Error| {
        chigiri::FieldError::public(error.to_string()).code("RECEIVER_ERROR")
    })
    .with_query(fields.clone())
    .with_mutation(fields.clone())
    .with_subscription(fields.clone())
    .with_device(fields.clone())
    .with_receiver(fields.clone())
    .with_transition(fields.clone())
    .with_source_capabilities(fields.clone())
    .with_recording_status(fields.clone())
    .with_recording_schedule_page(fields.clone())
    .with_recording_file_page(fields.clone())
    .with_recording_schedule(fields.clone())
    .with_recording_run(fields.clone())
    .with_recording_file(fields)
    .build();
    chigiri::Endpoint::builder(resolvers).inject(|components| {
        components.http().dangerously_disable_csrf_guard(
            "Application admits only POST GraphQL and exact Host/Origin-checked WebSocket upgrades; browsers cannot attach the default GET preflight header to a WebSocket handshake."
        );
    }).without_context().build()
}

impl generated::QueryResolver<(), Types, Error> for Fields {
    async fn recording_status<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
    ) -> Result<crate::recordings::Status, Error> {
        self.0.recorder()?.status().await
    }
    async fn recording_schedules<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        args: generated::QueryRecordingSchedulesArgs,
    ) -> Result<kanade_recording::Page<kanade_recording::Schedule>, Error> {
        if args.page < 0 {
            return Err(Error("Invalid page".into()));
        }
        self.0
            .recorder()?
            .store()
            .schedules(args.page as u64)
            .await
            .map_err(crate::recordings::error)
    }
    async fn recordings<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        args: generated::QueryRecordingsArgs,
    ) -> Result<kanade_recording::Page<kanade_recording::Recording>, Error> {
        if args.page < 0 {
            return Err(Error("Invalid page".into()));
        }
        self.0
            .recorder()?
            .store()
            .recordings(args.page as u64)
            .await
            .map_err(crate::recordings::error)
    }
    async fn devices<'a>(&'a self, _: FieldContext<'a, ()>) -> Result<Vec<Device>, Error> {
        if self.0.test_source {
            return Ok(self.0.devices.borrow().clone());
        }
        crate::source::devices(self.0.test_source).await
    }
    async fn receiver<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        args: generated::QueryReceiverArgs,
    ) -> Result<Snapshot, Error> {
        Ok(self.0.session(&args.stream_id)?.snapshot())
    }
}

impl generated::SubscriptionResolver<(), Types, Error> for Fields {
    type RecordingEventsEvent = i32;
    async fn subscribe_recording_events<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
    ) -> Result<SubscriptionSource<i32, Error>, Error> {
        Ok(
            SubscriptionSource::new(WatchStream::new(self.0.recorder()?.subscribe()).map(Ok))
                .with_overflow(chigiri::SubscriptionOverflow::DropOldest),
        )
    }
    async fn resolve_recording_events_event<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        _: &'a i32,
    ) -> Result<crate::recordings::Status, Error> {
        self.0.recorder()?.status().await
    }
    type DeviceEventsEvent = Vec<Device>;
    async fn subscribe_device_events<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
    ) -> Result<SubscriptionSource<Vec<Device>, Error>, Error> {
        Ok(
            SubscriptionSource::new(WatchStream::new(self.0.devices.subscribe()).map(Ok))
                .with_overflow(chigiri::SubscriptionOverflow::DropOldest),
        )
    }
    async fn resolve_device_events_event<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        event: &'a Vec<Device>,
    ) -> Result<Vec<Device>, Error> {
        Ok(event.clone())
    }
    type ReceiverEventsEvent = Snapshot;
    async fn subscribe_receiver_events<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        args: &'a generated::SubscriptionReceiverEventsArgs,
    ) -> Result<SubscriptionSource<Snapshot, Error>, Error> {
        let session = self.0.session(&args.stream_id)?;
        let source = WatchStream::new(session.status.subscribe()).map(Ok);
        Ok(
            SubscriptionSource::new(source)
                .with_overflow(chigiri::SubscriptionOverflow::DropOldest),
        )
    }
    async fn resolve_receiver_events_event<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        _: &'a generated::SubscriptionReceiverEventsArgs,
        event: &'a Snapshot,
    ) -> Result<Snapshot, Error> {
        Ok(event.clone())
    }
}

impl generated::DeviceResolver<(), Types, Error> for Fields {
    async fn id<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a Device,
    ) -> Result<String, Error> {
        Ok(parent.id.clone())
    }
    async fn name<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a Device,
    ) -> Result<String, Error> {
        Ok(parent.name.clone())
    }
    async fn serial<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a Device,
    ) -> Result<String, Error> {
        Ok(parent.serial.clone())
    }
}
