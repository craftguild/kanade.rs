//! Opt-in 81.3 MHz/WFM capture and offline NR comparison through the running owner.
use futures_util::{SinkExt, StreamExt};
use kanade_protocol::{DISCONTINUITY, Frame};
use serde_json::{Value, json};
use std::{
    error::Error,
    fs::File,
    io::{BufRead, BufReader, BufWriter, Read, Write},
    path::Path,
};
use tokio_tungstenite::{
    connect_async,
    tungstenite::{Message, client::IntoClientRequest},
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const FREQUENCY: u32 = 81_300_000;

async fn call(url: &str, query: &str, variables: Value) -> Result<Value> {
    let result: Value = reqwest::Client::new()
        .post(format!("{url}/graphql"))
        .json(&json!({"query":query,"variables":variables}))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    if let Some(errors) = result.get("errors") {
        return Err(errors.to_string().into());
    }
    Ok(result["data"].clone())
}

async fn capture(url: &str, directory: &Path, seconds: u64) -> Result<()> {
    if !(1..=300).contains(&seconds) {
        return Err("Capture length must be between 1 and 300 seconds".into());
    }
    std::fs::create_dir_all(directory)?;
    if directory.join("capture.frames").exists() {
        return Err("Capture already exists".into());
    }
    let inventory = call(url, "{devices{id name}}", json!({})).await?;
    let device = inventory["devices"][0]["id"]
        .as_str()
        .ok_or("No USB receiver found")?;
    let mut request = (url.replace("http:", "ws:") + "/stream/iq").into_client_request()?;
    request.headers_mut().insert("Origin", url.parse()?);
    let (mut socket, _) = connect_async(request).await?;
    let hello: Value = serde_json::from_str(&socket.next().await.ok_or("No hello")??.into_text()?)?;
    let id = hello["streamId"].as_str().ok_or("No stream identity")?;
    call(url, "mutation($id:String!,$device:String!){connectReceiver(streamId:$id,deviceId:$device){state}}",
        json!({"id":id,"device":device})).await?;
    call(url, "mutation($id:String!,$frequency:Int!){tuneReceiver(streamId:$id,channel:{frequencyHz:$frequency,bandwidthHz:150000}){state}}",
        json!({"id":id,"frequency":FREQUENCY})).await?;
    let started = call(
        url,
        "mutation($id:String!){startReceiver(streamId:$id){state sampleRateHz centerHz}}",
        json!({"id":id}),
    )
    .await?;
    let mut file = BufWriter::new(File::create(directory.join("capture.frames.part"))?);
    let mut previous: Option<kanade_protocol::Header> = None;
    let mut samples = 0u64;
    loop {
        let message = tokio::time::timeout(std::time::Duration::from_secs(4), socket.next())
            .await?
            .ok_or("Capture socket closed")??;
        let Message::Binary(bytes) = message else {
            continue;
        };
        let frame = Frame::parse(&bytes)?;
        if let Some(old) = previous
            && (frame.header.generation != old.generation
                || frame.header.sample_rate != old.sample_rate
                || frame.header.center_hz != old.center_hz
                || frame.header.sequence != old.sequence + 1
                || frame.header.flags & DISCONTINUITY != 0)
        {
            return Err("Capture changed or dropped I/Q; retry into a new directory".into());
        }
        file.write_all(&(bytes.len() as u32).to_le_bytes())?;
        file.write_all(&bytes)?;
        samples += frame.iq.len() as u64 / 2;
        previous = Some(frame.header);
        socket
            .send(Message::Text(
                json!({"ack":frame.header.sequence.to_string()})
                    .to_string()
                    .into(),
            ))
            .await?;
        if samples >= u64::from(frame.header.sample_rate) * seconds {
            break;
        }
    }
    call(url, "mutation($id:String!){stopReceiver(streamId:$id){state} disconnectReceiver(streamId:$id){state}}", json!({"id":id})).await?;
    socket.close(None).await?;
    file.flush()?;
    std::fs::rename(
        directory.join("capture.frames.part"),
        directory.join("capture.frames"),
    )?;
    std::fs::write(
        directory.join("capture.json"),
        serde_json::to_vec_pretty(&json!({
        "frequencyHz":FREQUENCY,"device":inventory["devices"][0],"samples":samples,
        "source":started["startReceiver"],"discontinuities":0}))?,
    )?;
    println!(
        "Captured {samples} samples at {FREQUENCY} Hz into {}",
        directory.display()
    );
    Ok(())
}

fn replay(directory: &Path, name: &str, bandwidth: u32, stereo: bool) -> Result<()> {
    use kanade_dsp::{Config, Mode, Options, Receiver, SquelchMode};
    use kanade_recording::{Encoding, codec::Writer};
    if !(100_000..=240_000).contains(&bandwidth) {
        return Err("WFM comparison bandwidth must be 100000–240000 Hz".into());
    }
    for reduce in [false, true] {
        let path = directory.join(format!("{name}-{}.wav", if reduce { "nr" } else { "off" }));
        if path.exists() {
            return Err("Comparison audio already exists".into());
        }
        let mut output = Writer::open(&path, &Encoding::default())?;
        let mut source = BufReader::new(File::open(directory.join("capture.frames"))?);
        let mut receiver: Option<Receiver> = None;
        let mut frames = 0usize;
        let mut peak = 0.0f32;
        let mut blocks = 0usize;
        let mut locked = 0usize;
        while !source.fill_buf()?.is_empty() {
            let mut length = [0; 4];
            source.read_exact(&mut length)?;
            let length = u32::from_le_bytes(length) as usize;
            if !(40..=40 + kanade_protocol::MAX_SAMPLES * 2).contains(&length) {
                return Err("Invalid frame length".into());
            }
            let mut bytes = vec![0; length];
            source.read_exact(&mut bytes)?;
            let frame = Frame::parse(&bytes)?;
            let receiver = match &mut receiver {
                Some(receiver) => receiver,
                slot @ None => slot.insert(Receiver::new(Config {
                    sample_rate: frame.header.sample_rate as f32,
                    audio_rate: 48_000.0,
                    offset_hz: (i64::from(FREQUENCY) - frame.header.center_hz as i64) as f32,
                    bandwidth_hz: bandwidth as f32,
                    mode: Mode::Wfm,
                    emphasis_us: 50.0,
                    squelch_dbfs: -120.0,
                    options: Options {
                        audio_mode: if stereo {
                            kanade_dsp::AudioMode::Auto
                        } else {
                            kanade_dsp::AudioMode::Mono
                        },
                        noise_reduction: reduce,
                        squelch_mode: SquelchMode::Off,
                        ..Options::default()
                    },
                })?),
            };
            let pcm = receiver.process(frame.iq)?;
            blocks += 1;
            locked += usize::from(receiver.stereo_locked());
            for sample in &pcm {
                if !sample.is_finite() {
                    return Err("Non-finite audio".into());
                }
                peak = peak.max(sample.abs());
            }
            frames += pcm.len() / 2;
            output.write(&pcm)?;
        }
        output.finish()?;
        println!(
            "{}: {frames} stereo frames, peak {peak:.4}, pilot locked {}, locked blocks {locked}/{blocks}, bandwidth {bandwidth}, stereo enabled {stereo}",
            path.display(),
            receiver.is_some_and(|receiver| receiver.stereo_locked())
        );
    }
    Ok(())
}

#[tokio::main]
async fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [action, url, directory] if action == "capture" => {
            capture(url, Path::new(directory), 12).await
        }
        [action, url, directory, seconds] if action == "capture" => {
            capture(url, Path::new(directory), seconds.parse()?).await
        }
        [action, directory, name] if action == "replay" => replay(Path::new(directory), name, 150_000, true),
        [action, directory, name, bandwidth] if action == "replay" => replay(Path::new(directory), name, bandwidth.parse()?, true),
        [action, directory, name, bandwidth, mode] if action == "replay" && matches!(mode.as_str(), "stereo" | "mono") => replay(Path::new(directory), name, bandwidth.parse()?, mode == "stereo"),
        _ => Err(
            "Usage: fm_noise_probe capture URL DIRECTORY [SECONDS] | replay DIRECTORY LABEL [BANDWIDTH_HZ [stereo|mono]]".into(),
        ),
    }
}
