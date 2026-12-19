//! AlPress command-line entry point.
#![forbid(unsafe_code)]

#[cfg(not(unix))]
compile_error!("AlPress CLI requires Unix. On Windows, build and run inside WSL.");

#[cfg(unix)]
mod history;
#[cfg(unix)]
mod terminal;
#[cfg(unix)]
use alpress::MAX_OUTPUT_BYTES as MAX_BYTES;

#[cfg(unix)]
fn main() -> std::process::ExitCode {
    terminal::dispatch()
}
