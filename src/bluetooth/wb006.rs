//! The Bluetooth Classic layer over `webbluetooth` 0.0.6 (`rfcomm` feature).
//! See [`super`] for the contract.

use anyhow::{anyhow, Result};
use webbluetooth::stream::{BoxStream, StreamExt};
use webbluetooth::Bluetooth;

use super::Paired;

/// The paired Classic devices.
pub(crate) async fn paired_devices() -> Result<Vec<Paired>> {
    let devices = Bluetooth::shared().paired_devices().await?;
    Ok(devices
        .into_iter()
        .filter_map(|d| {
            Some(Paired {
                address: d.address?.to_string(),
                name: d.name,
            })
        })
        .collect())
}

/// An RFCOMM connection to `address` on server `channel`.
pub(crate) async fn open(address: &str, channel: u8) -> Result<Rfcomm> {
    let ch = Bluetooth::shared()
        .open_rfcomm_channel(address, channel)
        .await?;
    Ok(Rfcomm(ch))
}

pub(crate) struct Rfcomm(webbluetooth::RfcommChannel);

impl Rfcomm {
    /// The received bytes. Only the first call returns them.
    pub fn incoming(&self) -> Result<Incoming> {
        let incoming = self
            .0
            .take_incoming()
            .ok_or_else(|| anyhow!("incoming data already taken"))?;
        Ok(Incoming(incoming.boxed()))
    }

    pub fn close(&self) {
        self.0.close();
    }
}

pub(crate) struct Incoming(BoxStream<'static, Vec<u8>>);

impl Incoming {
    pub async fn next(&mut self) -> Option<Vec<u8>> {
        self.0.next().await
    }
}
