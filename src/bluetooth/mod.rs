//! The Bluetooth Classic layer: the one place that names `webbluetooth`.
//!
//! [`crate::board`] talks to the device only through what this module exports, so
//! moving to another `webbluetooth` version means writing one file here, not
//! editing the driver. Which file is built is a Cargo feature — `wb-006` for
//! `webbluetooth` 0.0.6.
//!
//! # The contract
//!
//! | Item | What it is |
//! |---|---|
//! | `paired_devices()` | the paired Classic devices, as [`Paired`] (names where the platform reports them: macOS and Windows) |
//! | `open(address, channel)` | an RFCOMM connection to `address` on server `channel` |
//! | `Rfcomm` | `incoming()`, `close()` |
//! | `Incoming` | the received bytes, chunk by chunk: `next` |
//!
//! Errors are [`anyhow::Error`]: nothing of a particular `webbluetooth`
//! version crosses the boundary.
//!
//! On macOS, IOBluetooth delivers every Classic event on the **main** thread's
//! run loop: an app has one; a command-line program has to turn it (see
//! `webbluetooth::run_with_main_run_loop`), or `open` never completes.

#[cfg(feature = "wb-006")]
#[path = "wb006.rs"]
mod imp;

#[cfg(not(feature = "wb-006"))]
compile_error!(
    "enophone needs a webbluetooth version to build against: enable the `wb-006` \
     feature (it is on by default; `default-features = false` turns it off too)"
);

pub(crate) use imp::{open, paired_devices, Rfcomm};

/// A paired Bluetooth Classic device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Paired {
    /// `AA:BB:CC:DD:EE:FF`.
    pub address: String,
    pub name: Option<String>,
}
