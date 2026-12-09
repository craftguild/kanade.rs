//! Explicitly invoked hardware discovery and short capture; never run by tests.
use rtlsdr_nusb::Device;
use std::time::Duration;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let devices = Device::list().await?;
    for descriptor in &devices {
        println!(
            "USB {:04x}:{:04x} index={} serial={:?} product={:?}",
            descriptor.vid, descriptor.pid, descriptor.index, descriptor.serial, descriptor.product
        );
    }
    if devices.is_empty() {
        return Err("No RTL-SDR device found".into());
    }
    let mut device = Device::builder()
        .index(0)
        .raw_iq()
        .frequency_hz(80_512_000)
        .sample_rate_hz(2_000_000)
        .open()
        .await?;
    println!("Receiver: {:?}", device.info());
    println!(
        "Applied: {} Hz, {} samples/s",
        device.actual_frequency_hz(),
        device.actual_sample_rate_hz()
    );
    let mut stream = device.rx_stream()?;
    stream.start().await?;
    let mut bytes = 0;
    for _ in 0..8 {
        let block = tokio::time::timeout(Duration::from_secs(3), stream.next_block(None))
            .await??
            .ok_or("No sample block")?;
        bytes += block.raw_bytes().len();
    }
    println!("Captured {bytes} raw IQ bytes; stats: {:?}", stream.stats());
    stream.close().await?;
    device.shutdown().await?;
    println!("USB released");
    Ok(())
}
