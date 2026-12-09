//! Browser adapter for the shared DSP and IQ protocol.
use kanade_dsp::{Config, Mode, Receiver};
use kanade_protocol::{DISCONTINUITY, Frame, Header};
use wasm_bindgen::prelude::*;

include!(concat!(env!("OUT_DIR"), "/craftguild.rs"));

#[wasm_bindgen]
pub fn sbom() -> String {
    String::from_utf8_lossy(SBOM).into_owned()
}

#[wasm_bindgen]
pub struct BrowserReceiver {
    receiver: Receiver,
    config: Config,
    tuned_hz: f64,
    generation: Option<u32>,
    expected_generation: u32,
    sequence: Option<u64>,
    last_ack: String,
    center_hz: f64,
    reset_count: u32,
}

#[wasm_bindgen]
impl BrowserReceiver {
    #[wasm_bindgen(constructor)]
    pub fn new(audio_rate: f32) -> Result<Self, JsValue> {
        let config = Config {
            sample_rate: 2_048_000.0,
            audio_rate,
            offset_hz: -512_000.0,
            bandwidth_hz: 200_000.0,
            mode: Mode::Wfm,
            emphasis_us: 50.0,
            squelch_dbfs: -120.0,
            options: Default::default(),
        };
        let receiver = Receiver::new(config).map_err(js_error)?;
        Ok(Self {
            receiver,
            config,
            tuned_hz: 80_000_000.0,
            generation: None,
            expected_generation: 0,
            sequence: None,
            last_ack: String::new(),
            center_hz: 80_512_000.0,
            reset_count: 0,
        })
    }
    pub fn configure(
        &mut self,
        mode: &str,
        tuned_hz: f64,
        bandwidth: f32,
        emphasis: f32,
        squelch: f32,
        processing: &str,
    ) -> Result<(), JsValue> {
        let mode = match mode {
            "am" => Mode::Am,
            "wfm" => Mode::Wfm,
            "nfm" => Mode::Nfm,
            "dsb" => Mode::Dsb,
            "usb" => Mode::Usb,
            "lsb" => Mode::Lsb,
            "cw" => Mode::Cw,
            "raw" => Mode::Raw,
            _ => return Err(JsValue::from_str("Unknown demodulation mode")),
        };
        if !tuned_hz.is_finite() || !(100_000.0..=1_766_000_000.0).contains(&tuned_hz) {
            return Err(JsValue::from_str("Invalid tuned frequency"));
        }
        let config = Config {
            mode,
            offset_hz: (tuned_hz - self.center_hz) as f32,
            bandwidth_hz: bandwidth,
            emphasis_us: emphasis,
            squelch_dbfs: squelch,
            options: serde_json::from_str(processing).map_err(js_error)?,
            ..self.config
        };
        // A distant retune can precede the new RF-generation frame. Validate
        // parameters here; the actual offset is validated against that frame.
        Config {
            offset_hz: 0.0,
            ..config
        }
        .validate()
        .map_err(js_error)?;
        self.config = config;
        self.tuned_hz = tuned_hz;
        self.generation = None;
        self.sequence = None;
        self.reset_count += 1;
        Ok(())
    }
    pub fn expect_generation(&mut self, generation: u32) {
        self.expected_generation = generation;
    }
    pub fn process_iq(
        &mut self,
        iq: &[u8],
        sample_rate: u32,
        center_hz: u32,
        generation: u32,
        sequence: u64,
    ) -> Result<Vec<f32>, JsValue> {
        let bytes = Header {
            flags: 0,
            generation,
            sample_rate,
            center_hz: u64::from(center_hz),
            sequence,
        }
        .encode(iq)
        .map_err(js_error)?;
        self.process(&bytes)
    }
    pub fn process(&mut self, bytes: &[u8]) -> Result<Vec<f32>, JsValue> {
        let frame = Frame::parse(bytes).map_err(js_error)?;
        self.last_ack = frame.header.sequence.to_string();
        if frame.header.generation < self.expected_generation
            || self.generation.is_some_and(|g| frame.header.generation < g)
        {
            return Ok(Vec::new());
        }
        let reset = self.generation != Some(frame.header.generation)
            || self
                .sequence
                .is_some_and(|s| frame.header.sequence != s + 1)
            || frame.header.flags & DISCONTINUITY != 0;
        if reset {
            self.center_hz = frame.header.center_hz as f64;
            self.config.sample_rate = frame.header.sample_rate as f32;
            self.config.offset_hz = (self.tuned_hz - self.center_hz) as f32;
            self.receiver.configure(self.config).map_err(js_error)?;
            self.reset_count += 1;
        }
        self.generation = Some(frame.header.generation);
        self.sequence = Some(frame.header.sequence);
        self.receiver.process(frame.iq).map_err(js_error)
    }
    pub fn spectrum(&mut self) -> Vec<f32> {
        self.receiver.spectrum()
    }
    pub fn stereo_locked(&self) -> bool {
        self.receiver.stereo_locked()
    }
    pub fn signal_dbfs(&self) -> f32 {
        self.receiver.signal_dbfs()
    }
    pub fn reset_count(&self) -> u32 {
        self.reset_count
    }
    pub fn last_sequence(&self) -> String {
        self.last_ack.clone()
    }
    pub fn center_hz(&self) -> f64 {
        self.center_hz
    }
    pub fn sample_rate(&self) -> f32 {
        self.config.sample_rate
    }
}

fn js_error(error: impl std::fmt::Display) -> JsValue {
    JsValue::from_str(&error.to_string())
}
