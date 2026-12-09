use crate::domain::Device;
use tokio::{
    sync::watch,
    time::{Duration, interval},
};

pub fn start(test_source: bool, mut shutdown: watch::Receiver<bool>) -> watch::Sender<Vec<Device>> {
    #[cfg(feature = "test-source")]
    if test_source {
        return watch::channel(crate::source::fixture_devices()).0;
    }
    let _ = test_source;
    let (devices, _) = watch::channel(Vec::new());
    let publisher = devices.clone();
    tokio::spawn(async move {
        let mut tick = interval(Duration::from_secs(1));
        let mut failed = false;
        loop {
            tokio::select! {
                biased;
                _ = shutdown.changed() => break,
                _ = tick.tick() => {
                    match crate::source::devices(false).await {
                        Ok(mut found) => {
                            found.sort_by(|a, b| a.id.cmp(&b.id));
                            if failed { tracing::info!("USB discovery recovered"); }
                            failed = false;
                            publisher.send_if_modified(|current| {
                                if *current == found { return false; }
                                *current = found;
                                tracing::info!(devices = current.len(), "USB inventory updated");
                                true
                            });
                        }
                        Err(error) => {
                            if !failed { tracing::warn!(%error, "USB discovery failed; retaining the last inventory"); }
                            failed = true;
                        }
                    }
                }
            }
        }
    });
    devices
}
