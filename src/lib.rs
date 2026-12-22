//! # enophone
//!
//! A Rust driver for the **Enophone** EEG headphones (4 channels: A2, A1, C4, C3)
//! over Bluetooth Classic: framing, scaling, timestamps and row layout (board id
//! 37). Bluetooth goes through `webbluetooth`'s RFCOMM, isolated in one module
//! whose version the `wb-006` feature picks.
//!
//! On macOS, IOBluetooth needs the main thread's run loop turning: an app has
//! one; a command-line program wraps its work in
//! `enophone::webbluetooth::run_with_main_run_loop`.
//!
//! The API is the [`core::Board`] trait:
//! `prepare_session`, `start_stream`, `get_board_data` /
//! `get_current_board_data`, `insert_marker`, `stop_stream`,
//! `release_session`. Data comes back as one `Vec<f64>` per row of the board
//! descriptor ([`descr`]).
//!
//! ```no_run
//! use enophone::prelude::*;
//!
//! # fn main() -> enophone::Result<()> {
//! // mac_address empty: the paired device named like "…nophone…".
//! let mut board = Enophone::new(InputParams::default());
//! board.prepare_session()?;
//! board.start_stream(DEFAULT_BUFFER_SIZE, "")?;
//! std::thread::sleep(std::time::Duration::from_secs(1));
//! let data = board.get_board_data(None, Preset::Default)?;
//! board.release_session()?;
//! # Ok(())
//! # }
//! ```

mod bluetooth;
pub mod board;
pub mod core;
pub mod descr;
#[cfg(feature = "lsl")]
mod lsl;

pub use crate::core::{Error, Result};

/// The `rlsl` the LSL outlets are built on (feature `rlsl-013`). Use it from
/// here rather than depending on `rlsl` yourself, so both stay one version.
#[cfg(feature = "rlsl-013")]
pub use rlsl;

/// The `webbluetooth` this crate is built against. Use it from here rather than
/// depending on `webbluetooth` yourself: Cargo treats each 0.0.x as
/// incompatible with the next, and two copies are two Bluetooth sessions.
/// On macOS, a command-line program reading a Classic device has to turn the
/// main thread's run loop: `webbluetooth::run_with_main_run_loop`.
#[cfg(feature = "wb-006")]
pub use webbluetooth;

pub mod prelude {
    pub use crate::board::Enophone;
    pub use crate::core::{Board, InputParams, DEFAULT_BUFFER_SIZE};
    pub use crate::descr::{BoardDescr, Preset};
}
