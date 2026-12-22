# enophone

Rust driver for the **Enophone** EEG headphones (A2, A1, C4, C3) over Bluetooth
Classic RFCOMM (board id 37): RFCOMM channel 1, the device found among paired devices by name
(`nophone`) when no address is given, `bS`-led 20-byte frames of big-endian
`i32`s, the package number from the first, and EEG at a 5 V reference and a
gain of 100 to µV.

Bluetooth goes through [`webbluetooth`](https://crates.io/crates/webbluetooth)'s
RFCOMM, all of it in `src/bluetooth/`; the version is the `wb-006` feature (on
by default), and the crate re-exports it as `enophone::webbluetooth`. On macOS
IOBluetooth needs the main thread's run loop: an app has one; a command-line
program wraps its work in `enophone::webbluetooth::run_with_main_run_loop`.

```rust
use enophone::prelude::*;

fn main() -> enophone::Result<()> {
    // mac_address empty: the paired device named like "…nophone…".
    let mut board = Enophone::new(InputParams::default());
    board.prepare_session()?;
    board.start_stream(DEFAULT_BUFFER_SIZE, "")?;
    std::thread::sleep(std::time::Duration::from_secs(1));
    let data = board.get_board_data(None, Preset::Default)?;
    board.release_session()?;
    Ok(())
}
```

The API is one `Board` trait: `prepare_session`, `start_stream`,
`get_board_data` / `get_current_board_data`, `insert_marker`, `stop_stream`,
`release_session`. Data comes back as one `Vec<f64>` per row of the board
descriptor (`descr`).

Streamers: pass `file://<path>:w`,
`streaming_board://<multicast ip>:<port>` or `plotjuggler_udp://<ip>:<port>` to
`start_stream`, or add and remove them with `add_streamer` / `delete_streamer`.

With the `rlsl-013` feature, `lsl://<name>:<group>` streams a preset to a Lab
Streaming Layer outlet (through [`rlsl`](https://crates.io/crates/rlsl), re-exported
as `enophone::rlsl`). `rlsl` is GPL-3.0, so a build with that feature is GPL-3.0.

MIT licensed.
