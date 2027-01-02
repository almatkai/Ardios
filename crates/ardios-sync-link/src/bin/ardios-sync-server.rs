#[cfg(unix)]
#[path = "../daemon/mod.rs"]
mod daemon;

#[cfg(unix)]
fn main() -> std::process::ExitCode {
    daemon::main()
}

#[cfg(not(unix))]
fn main() -> std::process::ExitCode {
    eprintln!("ardios-sync-server runs on Linux and macOS. On Windows, run it in Docker.");
    std::process::ExitCode::FAILURE
}
