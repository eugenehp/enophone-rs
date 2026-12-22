//! cargo run --example stream -- [address]

use enophone::prelude::*;

fn run() -> enophone::Result<()> {
    let mac_address = std::env::args().nth(1).unwrap_or_default();
    let mut board = Enophone::new(InputParams {
        mac_address,
        ..Default::default()
    });
    board.prepare_session()?;
    println!("device {}", board.address());
    board.start_stream(DEFAULT_BUFFER_SIZE, "")?;
    std::thread::sleep(std::time::Duration::from_secs(5));
    board.stop_stream()?;
    let d = board.descr(Preset::Default).expect("default preset");
    let data = board.get_board_data(None, Preset::Default)?;
    println!("{}: {} samples", d.name, data[d.timestamp_channel].len());
    board.release_session()
}

fn main() -> enophone::Result<()> {
    enophone::webbluetooth::run_with_main_run_loop(run)
}
