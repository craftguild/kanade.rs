use crate::{
    domain::{Capabilities, Error},
    graphql::{Fields, Types},
};
use chigiri::FieldContext;

impl generated::SourceCapabilitiesResolver<(), Types, Error> for Fields {
    async fn max_sample_rate_hz<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a Capabilities,
    ) -> Result<Option<i32>, Error> {
        Ok(parent
            .max_sample_rate_hz
            .and_then(|value| i32::try_from(value).ok()))
    }
    async fn tuner_agc<'a>(
        &'a self,
        _: FieldContext<'a, ()>,
        parent: &'a Capabilities,
    ) -> Result<Option<bool>, Error> {
        Ok(parent.tuner_agc)
    }
}
