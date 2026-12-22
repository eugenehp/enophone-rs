//! The Enophone driver.
//!
//! Bluetooth Classic, over RFCOMM (server channel 1 unless `params.ip_port`
//! says otherwise), through `crate::bluetooth` — the one module that names a
//! `webbluetooth` version. The device is `params.mac_address`, or else the
//! paired device whose name contains `nophone`.
//!
//! A frame is `b`, `S`, then 18 bytes; with those two it is five big-endian
//! `i32`: the package number (low 16 bits of the first) and four EEG
//! channels (A2, A1, C4, C3), each a 24-bit sample in the top bytes, at a
//! 5 V reference and a gain of 100.

use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use crate::bluetooth::{self, Rfcomm};
use crate::core::{timestamp, Board, Buffers, Error, InputParams, Result};
use crate::descr::{self, BoardDescr, Preset};

/// The RFCOMM server channel Enophones listen on.
pub const DEFAULT_CHANNEL: u8 = 1;
/// What a paired device's name has to contain to be picked automatically.
pub const NAME_SELECTOR: &str = "nophone";
/// How long `start_stream` waits for the first frame.
pub const FIRST_FRAME_TIMEOUT: Duration = Duration::from_secs(5);

const FRAME_SIZE: usize = 20;

/// One frame (all 20 bytes, `bS` included) as a row; timestamp left at 0.
pub fn decode_frame(frame: &[u8; FRAME_SIZE], d: &BoardDescr) -> Vec<f64> {
    let mut row = vec![0.0; d.num_rows];
    for i in 0..5 {
        let val = i32::from_be_bytes(frame[4 * i..4 * i + 4].try_into().expect("4 bytes"));
        if i == 0 {
            row[d.package_num_channel.expect("package_num_channel")] = f64::from(val % 65536);
        } else {
            let volts = f64::from(val / 256) * 5.0 / 8_388_608.0;
            row[d.eeg_channels[i - 1]] = volts / 100.0 * 1_000_000.0;
        }
    }
    row
}

/// Finds frames in the byte stream: wait for
/// `b`; the next byte must be `S` (otherwise both are dropped); then the 18
/// remaining bytes.
#[derive(Debug, Default)]
pub struct Framer {
    buf: Vec<u8>,
    seen_first_b: bool,
}

/// What a byte fed to the [`Framer`] produced.
#[derive(Debug, PartialEq)]
pub enum Framed {
    Nothing,
    /// A `b`, the moment the frame is timestamped. `first` is true for
    /// the first one of the stream.
    Start {
        first: bool,
    },
    Frame(Box<[u8; FRAME_SIZE]>),
}

impl Framer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, byte: u8) -> Framed {
        match self.buf.len() {
            0 => {
                if byte != b'b' {
                    return Framed::Nothing;
                }
                self.buf.push(byte);
                let first = !self.seen_first_b;
                self.seen_first_b = true;
                Framed::Start { first }
            }
            1 => {
                if byte == b'S' {
                    self.buf.push(byte);
                } else {
                    self.buf.clear();
                }
                Framed::Nothing
            }
            _ => {
                self.buf.push(byte);
                if self.buf.len() < FRAME_SIZE {
                    return Framed::Nothing;
                }
                let frame: [u8; FRAME_SIZE] =
                    std::mem::take(&mut self.buf).try_into().expect("20 bytes");
                Framed::Frame(Box::new(frame))
            }
        }
    }
}

async fn discover(selector: &str) -> Result<String> {
    let paired = bluetooth::paired_devices()
        .await
        .map_err(|e| Error::General(format!("failed to autodiscover device: {e:#}")))?;
    paired
        .into_iter()
        .find(|p| p.name.as_deref().is_some_and(|n| n.contains(selector)))
        .map(|p| p.address)
        .ok_or_else(|| Error::BoardNotReady("check that device paired and connected".into()))
}

#[derive(Debug, Default)]
struct FirstFrame {
    received: Mutex<bool>,
    cv: Condvar,
}

/// An Enophone. `params.mac_address` is its Bluetooth address (found among
/// paired devices by name when empty); `params.ip_port` the RFCOMM channel
/// (1 when unset).
pub struct Enophone {
    params: InputParams,
    buffers: Buffers,
    rt: tokio::runtime::Runtime,
    initialized: bool,
    link: Option<Rfcomm>,
    task: Option<tokio::task::JoinHandle<()>>,
}

impl Enophone {
    pub fn new(params: InputParams) -> Self {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("tokio runtime");
        Self {
            params,
            buffers: Buffers::new(descr::ENOPHONE),
            rt,
            initialized: false,
            link: None,
            task: None,
        }
    }

    /// The device's Bluetooth address, once known.
    pub fn address(&self) -> &str {
        &self.params.mac_address
    }
}

impl Board for Enophone {
    fn board_id(&self) -> i32 {
        descr::ENOPHONE_ID
    }

    fn buffers(&self) -> &Buffers {
        &self.buffers
    }

    fn is_prepared(&self) -> bool {
        self.initialized
    }

    fn prepare_session(&mut self) -> Result<()> {
        if self.initialized {
            log::info!("Session is already prepared");
            return Ok(());
        }
        if self.params.ip_port <= 0 {
            self.params.ip_port = i32::from(DEFAULT_CHANNEL);
        }
        log::info!("Use bluetooth port: {}", self.params.ip_port);
        if self.params.mac_address.is_empty() {
            log::warn!("mac address is not provided, trying to autodiscover device");
            self.params.mac_address = self.rt.block_on(discover(NAME_SELECTOR))?;
            log::info!("found device {}", self.params.mac_address);
        }
        self.initialized = true;
        Ok(())
    }

    /// Opens the RFCOMM link and waits up to 5 s for the first frame.
    fn start_stream(&mut self, buffer_size: usize, streamer_params: &str) -> Result<()> {
        if !self.initialized {
            return Err(Error::BoardNotCreated);
        }
        if self.link.is_some() {
            return Err(Error::StreamAlreadyRunning);
        }
        self.buffers.prepare(buffer_size, streamer_params)?;
        let channel = u8::try_from(self.params.ip_port).map_err(|_| {
            Error::InvalidArguments(format!("RFCOMM channel {}", self.params.ip_port))
        })?;
        let link = self
            .rt
            .block_on(bluetooth::open(&self.params.mac_address, channel))
            .map_err(|e| Error::BoardNotReady(format!("failed to open bt connection: {e:#}")))?;
        let mut incoming = link
            .incoming()
            .map_err(|e| Error::General(format!("{e:#}")))?;
        let first = Arc::new(FirstFrame::default());
        let first_task = Arc::clone(&first);
        let buffers = self.buffers.clone();
        let d = self.buffers.descr(Preset::Default).expect("default preset");
        self.task = Some(self.rt.spawn(async move {
            let mut framer = Framer::new();
            let mut frame_time = 0.0;
            while let Some(bytes) = incoming.next().await {
                for &b in &bytes {
                    match framer.push(b) {
                        Framed::Nothing => {}
                        Framed::Start { first } => {
                            frame_time = timestamp();
                            if first {
                                *first_task.received.lock().expect("first lock") = true;
                                first_task.cv.notify_all();
                                log::debug!("start streaming");
                            }
                        }
                        Framed::Frame(frame) => {
                            let mut row = decode_frame(&frame, d);
                            row[d.timestamp_channel] = frame_time;
                            buffers.push_package(&mut row, Preset::Default);
                        }
                    }
                }
            }
        }));
        self.link = Some(link);

        let got = first.received.lock().expect("first lock");
        let (got, _) = first
            .cv
            .wait_timeout_while(got, FIRST_FRAME_TIMEOUT, |g| !*g)
            .expect("first lock");
        if !*got {
            drop(got);
            log::error!("no data received in 5 sec, stopping thread");
            let _ = self.stop_stream();
            return Err(Error::BoardNotReady("no data received".into()));
        }
        Ok(())
    }

    fn stop_stream(&mut self) -> Result<()> {
        let link = self.link.take().ok_or(Error::StreamThreadNotRunning)?;
        if let Some(task) = self.task.take() {
            task.abort();
        }
        link.close();
        Ok(())
    }

    fn release_session(&mut self) -> Result<()> {
        if self.initialized {
            let _ = self.stop_stream();
            self.buffers.free();
        }
        self.initialized = false;
        Ok(())
    }

    fn config_board(&mut self, _config: &str) -> Result<String> {
        Err(Error::Unsupported(
            "config_board is not supported for Enophone".into(),
        ))
    }
}

impl Drop for Enophone {
    fn drop(&mut self) {
        let _ = self.release_session();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(num: i32, eeg: [i32; 4]) -> Vec<u8> {
        let mut f = Vec::new();
        f.extend_from_slice(&num.to_be_bytes());
        for v in eeg {
            f.extend_from_slice(&v.to_be_bytes());
        }
        f[0] = b'b';
        f[1] = b'S';
        f
    }

    #[test]
    fn framing_and_decoding() {
        let d = &descr::ENOPHONE[0].1;
        let mut framer = Framer::new();
        let mut stream = vec![0x00, b'b', b'x']; // a `b` without `S` is dropped
        stream.extend(frame(0x0000_0102, [256, -256, 512 * 256, 0]));
        let mut out = Vec::new();
        for b in stream {
            out.push(framer.push(b));
        }
        assert_eq!(out[1], Framed::Start { first: true });
        assert_eq!(out[3], Framed::Start { first: false });
        let Framed::Frame(f) = out.last().unwrap() else {
            panic!("no frame")
        };
        let row = decode_frame(f, d);
        // The first `i32` holds `bS` in its top bytes; the package number is
        // its low 16 bits.
        let first = i32::from_be_bytes([b'b', b'S', 0x01, 0x02]);
        assert_eq!(row[0], f64::from(first % 65536));
        let uv = |raw: i32| f64::from(raw / 256) * 5.0 / 8_388_608.0 / 100.0 * 1e6;
        assert_eq!(row[1], uv(256));
        assert_eq!(row[2], uv(-256));
        assert_eq!(row[3], uv(512 * 256));
    }
}
