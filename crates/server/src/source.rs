use crate::domain::{Capabilities, Device as Descriptor, Error, Rf};
use rtlsdr_nusb::{Device, GainConfig, RawIq, RxStream};

pub enum Source {
    Usb {
        device: Box<Device<RawIq>>,
        stream: Option<RxStream<RawIq>>,
    },
    #[cfg(feature = "test-source")]
    Test(crate::test_source::TestSource),
}

/// RTL adapter contract; this is not a measurement of an individual receiver.
pub fn backend_capabilities() -> Capabilities {
    Capabilities {
        tuner_agc: Some(true),
        max_sample_rate_hz: Some(3_200_000),
    }
}

pub async fn devices(test_source: bool) -> Result<Vec<Descriptor>, Error> {
    #[cfg(feature = "test-source")]
    if test_source {
        return Ok(fixture_devices());
    }
    let _ = test_source;
    Ok(Device::list()
        .await?
        .into_iter()
        .map(|d| Descriptor {
            id: d
                .serial
                .clone()
                .map(|s| format!("serial:{s}"))
                .unwrap_or_else(|| format!("index:{}", d.index)),
            name: format!(
                "{} {}",
                d.manufacturer.unwrap_or_default(),
                d.product.unwrap_or_else(|| "RTL-SDR".into())
            )
            .trim()
            .to_owned(),
            serial: d.serial.unwrap_or_default(),
        })
        .collect())
}

#[cfg(feature = "test-source")]
pub fn fixture_devices() -> Vec<Descriptor> {
    vec![Descriptor {
        id: "test-iq".into(),
        name: "Test I/Q · FM stereo / AM".into(),
        serial: "SYNTHETIC".into(),
    }]
}

impl Source {
    pub fn capabilities(&self) -> Capabilities {
        backend_capabilities()
    }
    pub fn supports_hf(&self) -> bool {
        match self {
            Self::Usb { device, .. } => device.info().rtl_sdr_blog_v4,
            #[cfg(feature = "test-source")]
            Self::Test(_) => true,
        }
    }
    pub fn tuner(&self) -> String {
        match self {
            Self::Usb { device, .. } => format!("{:?}", device.info().tuner),
            #[cfg(feature = "test-source")]
            Self::Test(_) => "Synthetic IQ".into(),
        }
    }
    pub fn validate(&self, rf: Rf) -> Result<(), Error> {
        rf.validate()?;
        let native_hf = match self {
            Self::Usb { device, .. } => device.info().rtl_sdr_blog_v4,
            #[cfg(feature = "test-source")]
            Self::Test(_) => true,
        };
        if rf.center_hz < 28_800_000 && !native_hf {
            return Err(Error(
                "HF reception is not supported by this receiver.".into(),
            ));
        }
        Ok(())
    }
    pub async fn open(id: &str, test_source: bool) -> Result<Self, Error> {
        #[cfg(feature = "test-source")]
        if test_source && id == "test-stall" {
            return Ok(Self::Test(crate::test_source::TestSource::stalled()));
        }
        #[cfg(feature = "test-source")]
        if test_source && id.starts_with("test-iq") {
            return Ok(Self::Test(crate::test_source::TestSource::default()));
        }
        let _ = test_source;
        let mut builder = Device::builder()
            .raw_iq()
            .frequency_hz(Rf::default().center_hz as u64);
        if let Some(serial) = id.strip_prefix("serial:") {
            builder = builder.serial(serial);
        } else if let Some(index) = id
            .strip_prefix("index:")
            .and_then(|s| s.parse::<usize>().ok())
        {
            builder = builder.index(index);
        } else {
            return Err(Error(
                "Unknown receiver identity; refresh the device list".into(),
            ));
        }
        let device = builder.open().await?;
        let stream = device.rx_stream()?;
        Ok(Self::Usb {
            device: Box::new(device),
            stream: Some(stream),
        })
    }
    pub async fn configure(&mut self, rf: Rf) -> Result<Rf, Error> {
        match self {
            Self::Usb { device, .. } => {
                let gain = rf
                    .gain_db
                    .map(|db| GainConfig::Manual(db as f32))
                    .unwrap_or(GainConfig::Auto);
                let config = Device::builder()
                    .raw_iq()
                    .frequency_hz(rf.center_hz as u64)
                    .sample_rate_hz(rf.sample_rate_hz)
                    .gain(gain)
                    .correction_ppm(rf.ppm)
                    .config()?;
                device.configure(&config).await?;
                Ok(Rf {
                    center_hz: device.actual_frequency_hz() as u32,
                    sample_rate_hz: device.actual_sample_rate_hz(),
                    ..rf
                })
            }
            #[cfg(feature = "test-source")]
            Self::Test(source) => {
                source.rf = rf;
                Ok(rf)
            }
        }
    }
    pub async fn start(&mut self) -> Result<(), Error> {
        match self {
            Self::Usb { stream, .. } => {
                stream.as_mut().unwrap().start().await?;
            }
            #[cfg(feature = "test-source")]
            Self::Test(source) => source.restart(),
        }
        Ok(())
    }
    pub async fn stop(&mut self) -> Result<(), Error> {
        match self {
            Self::Usb { stream, .. } => {
                stream.as_mut().unwrap().stop().await?;
            }
            #[cfg(feature = "test-source")]
            Self::Test(_) => {}
        }
        Ok(())
    }
    pub async fn read(&mut self) -> Result<Vec<u8>, Error> {
        match self {
            Self::Usb { stream, .. } => {
                let block = stream.as_mut().unwrap().next_block(None).await?;
                block
                    .map(|b| b.raw_bytes().to_vec())
                    .ok_or_else(|| Error("USB stream returned no samples".into()))
            }
            #[cfg(feature = "test-source")]
            Self::Test(source) => Ok(source.read().await),
        }
    }
    pub async fn close(mut self) -> Result<(), Error> {
        match &mut self {
            Self::Usb { device, stream } => {
                let stopped = if let Some(stream) = stream.take() {
                    stream.close().await.map(|_| ())
                } else {
                    Ok(())
                };
                let powered_off = device.shutdown().await;
                stopped.and(powered_off)?;
            }
            #[cfg(feature = "test-source")]
            Self::Test(_) => {}
        }
        Ok(())
    }
}
