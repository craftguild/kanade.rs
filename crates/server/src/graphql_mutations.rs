use crate::{
    actor::Operation,
    domain::{Error, Rf, Snapshot},
    graphql::{Fields, Types},
};
use chigiri::FieldContext;
impl generated::MutationResolver<(), Types, Error> for Fields {
    async fn create_recording_schedule<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        args: generated::MutationCreateRecordingScheduleArgs<Types>,
    ) -> Result<kanade_recording::Schedule, Error> {
        self.0
            .recorder()?
            .save_schedule(
                None,
                crate::graphql_recording_input::schedule(args.configuration)?,
            )
            .await
    }
    async fn update_recording_schedule<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        args: generated::MutationUpdateRecordingScheduleArgs<Types>,
    ) -> Result<kanade_recording::Schedule, Error> {
        self.0
            .recorder()?
            .save_schedule(
                Some(&args.id),
                crate::graphql_recording_input::schedule(args.configuration)?,
            )
            .await
    }
    async fn delete_recording_schedule<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        args: generated::MutationDeleteRecordingScheduleArgs,
    ) -> Result<bool, Error> {
        self.0.recorder()?.delete_schedule(&args.id).await
    }
    async fn start_recording<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        args: generated::MutationStartRecordingArgs<Types>,
    ) -> Result<kanade_recording::Run, Error> {
        self.0
            .recorder()?
            .start(
                crate::graphql_recording_input::request(args.configuration)?,
                args.request_id,
            )
            .await
    }
    async fn stop_recording<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        args: generated::MutationStopRecordingArgs,
    ) -> Result<bool, Error> {
        self.0.recorder()?.stop(&args.id).await
    }
    async fn delete_recording<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        args: generated::MutationDeleteRecordingArgs,
    ) -> Result<bool, Error> {
        self.0.recorder()?.delete_file(&args.id).await
    }

    async fn center_receiver<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        args: generated::MutationCenterReceiverArgs,
    ) -> Result<Snapshot, Error> {
        self.0.execute(args.stream_id, Operation::Center).await
    }
    async fn tune_receiver<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        args: generated::MutationTuneReceiverArgs,
    ) -> Result<Snapshot, Error> {
        self.0
            .execute(
                args.stream_id,
                Operation::Tune(
                    crate::channel::Channel {
                        frequency_hz: args.channel.frequency_hz as u32,
                        bandwidth_hz: args.channel.bandwidth_hz as u32,
                    }
                    .validate()?,
                ),
            )
            .await
    }
    async fn connect_receiver<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        args: generated::MutationConnectReceiverArgs,
    ) -> Result<Snapshot, Error> {
        self.0
            .execute(args.stream_id, Operation::Connect(args.device_id))
            .await
    }
    async fn configure_receiver<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        args: generated::MutationConfigureReceiverArgs,
    ) -> Result<Snapshot, Error> {
        let gain_db = match args.config.gain_db {
            chigiri::Input::Value(g) => Some(g),
            _ => None,
        };
        let rf = Rf {
            center_hz: args.config.center_hz as u32,
            sample_rate_hz: args.config.sample_rate_hz as u32,
            gain_db,
            ppm: args.config.ppm,
        }
        .validate()?;
        self.0
            .execute(args.stream_id, Operation::Configure(rf))
            .await
    }
    async fn start_receiver<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        args: generated::MutationStartReceiverArgs,
    ) -> Result<Snapshot, Error> {
        self.0.execute(args.stream_id, Operation::Start).await
    }
    async fn stop_receiver<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        args: generated::MutationStopReceiverArgs,
    ) -> Result<Snapshot, Error> {
        self.0.execute(args.stream_id, Operation::Stop).await
    }
    async fn disconnect_receiver<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        args: generated::MutationDisconnectReceiverArgs,
    ) -> Result<Snapshot, Error> {
        self.0.execute(args.stream_id, Operation::Disconnect).await
    }
}
