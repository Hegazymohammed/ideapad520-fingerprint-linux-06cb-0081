//! Command line of fp0081d.
//!   fp0081d info       reads the sensor's version and partitions
//!   fp0081d check      tests whether the sensor is paired with this laptop (needs root); exit
//!                      code 3 means that it must be paired first
//!   fp0081d capture    takes pictures of one touch and says how good they are (needs root)
//!   fp0081d run        the fingerprint service, until Ctrl+C or "systemctl stop" (needs root)

use std::io::Write;
use std::ops::ControlFlow;
use std::path::Path;
use std::process::ExitCode;
use std::thread;
use std::time::{Duration, Instant};

use fp0081d::capture::{capture, for_at_most, load_program};
use fp0081d::error::{Error, Result};
use fp0081d::fprintd::Watcher;
use fp0081d::matcher::Features;
use fp0081d::pairing::HostIdentity;
use fp0081d::sensor::{read_info, with_one_retry, Connection, Device};
use fp0081d::service::Service;
use fp0081d::templates::Templates;
use fp0081d::usb::UsbSensor;
use signal_hook::consts::{SIGINT, SIGTERM};
use signal_hook::iterator::Signals;

/// The same folders and socket as the Python version, so enrolled fingers keep working.
const TEMPLATES: &str = "/var/lib/fp0081/templates";
const FPRINTD_FOLDER: &str = "/var/lib/fprint";
const FPRINTD_SOCKET: &str = "/run/fprintd-0081/sock";
const RETRY_PAUSE: Duration = Duration::from_secs(2);

fn info() -> Result<()> {
    eprintln!("Asking the sensor (this takes at most about 15 seconds)...");
    let (rom, flash) = with_one_retry(RETRY_PAUSE, || read_info(&mut UsbSensor::open()?))?;
    println!(
        "ROM: version {}.{}, build {}, product {:#04x}, time {}",
        rom.major, rom.minor, rom.build, rom.product, rom.timestamp
    );
    println!(
        "Flash: chip {:x}:{:x}, {} blocks of {} bytes",
        flash.jedec.0, flash.jedec.1, flash.blocks, flash.block_size
    );
    for p in &flash.partitions {
        println!(
            "  partition {}: type {}, access {}, offset {:#08x}, size {:#08x}",
            p.id, p.kind, p.access, p.offset, p.size
        );
    }
    flash.require_paired()?;
    println!("OK: the sensor answers and is paired.");
    Ok(())
}

/// Opens the encrypted connection and restarts the sensor. Changes nothing.
fn check() -> Result<()> {
    let host = HostIdentity::read()?;
    with_one_retry(RETRY_PAUSE, || Connection::open(&host))?.restart()?;
    println!("OK: the sensor is paired with this laptop.");
    Ok(())
}

/// Prints one step with its time.
fn step<T>(name: &str, action: impl FnOnce() -> Result<T>) -> Result<T> {
    print!("{name}... ");
    let _ = std::io::stdout().flush();
    let start = Instant::now();
    let result = action();
    let word = if result.is_ok() { "OK" } else { "failed" };
    println!("{word} ({} ms)", start.elapsed().as_millis());
    result
}

/// Pictures stay in memory: nothing is saved, and only counts and scores are printed.
fn capture_test() -> Result<()> {
    let host = HostIdentity::read()?;
    // An earlier program may have left something running, so restart the sensor first.
    let old = step("Opening the encrypted connection", || {
        with_one_retry(RETRY_PAUSE, || Connection::open(&host))
    })?;
    step("Restarting the sensor", || old.restart())?;
    let mut sensor = step("Opening the connection again", || {
        with_one_retry(RETRY_PAUSE, || Connection::open(&host))
    })?;
    let result = one_touch(&mut sensor);
    // Leave the sensor idle, also after an error.
    let restarted = step("Restarting the sensor", || sensor.restart());
    result.and(restarted.map(|_| ()))
}

fn one_touch(sensor: &mut Connection) -> Result<()> {
    step("Loading the capture program", || load_program(sensor))?;
    println!("\n>>> Put your finger on the sensor now and hold it for a second (20 seconds) <<<\n");
    let mut images = Vec::new();
    capture(sensor, for_at_most(Duration::from_secs(20)), |image| {
        images.push((Instant::now(), image));
        ControlFlow::Continue(())
    })?;
    let Some((first, _)) = images.first() else {
        println!("No finger came. The connection works; run the test again.");
        return Ok(());
    };
    println!("Got {} pictures.", images.len());
    let last = Features::of(&images[images.len() - 1].1)?;
    let mut good = 0;
    for (n, (time, image)) in images.iter().enumerate() {
        let is_good = image.is_good_enough();
        good += usize::from(is_good);
        println!(
            "  picture {}: after {} ms, {}, score against the last one: {}",
            n + 1,
            (*time - *first).as_millis(),
            if is_good { "good" } else { "too weak" },
            Features::of(image)?.score(&last)?
        );
    }
    match good {
        0 => println!("The pictures are too weak. Try again and cover the whole sensor."),
        _ => println!("OK: Rust can take pictures with this sensor."),
    }
    Ok(())
}

fn run() -> Result<()> {
    let host = HostIdentity::read()?;
    let templates = Templates::open(Path::new(TEMPLATES), Path::new(FPRINTD_FOLDER))?;
    let watcher = Watcher::start()?;

    let mut signals = Signals::new([SIGINT, SIGTERM])
        .map_err(|e| Error::File("listening for the stop signal", e.kind()))?;
    let stop = watcher.clone();
    thread::spawn(move || {
        if signals.forever().next().is_some() {
            stop.stop();
        }
    });

    let mut service = Service {
        watcher,
        templates,
        socket: FPRINTD_SOCKET.into(),
        open: || Connection::open(&host),
    };
    service.run()?;
    eprintln!("stopped");
    Ok(())
}

fn main() -> ExitCode {
    let arguments: Vec<_> = std::env::args().skip(1).collect();
    let result = match arguments.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["info"] => info(),
        ["check"] => check(),
        ["capture"] => capture_test(),
        ["run"] => run(),
        _ => {
            eprintln!("usage: fp0081d info | check | capture | run");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            if e == Error::Busy {
                eprintln!("Stop the current service first: sudo systemctl stop fp0081-bridge");
            }
            match e {
                // packaging/fp0081-setup offers pairing only for this code.
                Error::NotPaired | Error::OtherPairing => ExitCode::from(3),
                _ => ExitCode::FAILURE,
            }
        }
    }
}
