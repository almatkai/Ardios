mod control;
mod settings;

use ardios_sync_link::{Invitation, LinkError, Server};
use control::{Ask, Tell};
use settings::Settings;
use std::process::ExitCode;
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, BufReader};

const HELP: &str = "ardios-sync-server: your own Ardios sync server

  run              serve (reads ARDIOS_SYNC_DATA, _PORT, _QUOTA_GB, _RELAY, _PUBLIC)
  invite           show a one-time QR code and approve the device that uses it
  devices          list the devices that may sync
  remove <id>      remove a device and disconnect it

The server keeps sealed files only. It never has your recovery phrase and can't read your data.";

pub fn main() -> ExitCode {
    let mut arguments = std::env::args().skip(1);
    let command = arguments.next();
    let settings = match Settings::read(|name| std::env::var(name).ok()) {
        Ok(settings) => settings,
        Err(problem) => return failed(&problem),
    };
    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(problem) => return failed(&problem.to_string()),
    };
    let outcome = match command.as_deref() {
        Some("run") => runtime.block_on(Box::pin(run(settings))),
        Some("invite") => runtime.block_on(invite(&settings)),
        Some("devices") => runtime.block_on(devices(&settings)),
        Some("remove") => match arguments.next() {
            Some(device) => runtime.block_on(remove(&settings, device)),
            None => Err("Say which device: ardios-sync-server remove <id>".into()),
        },
        _ => {
            println!("{HELP}");
            Ok(())
        }
    };
    runtime.shutdown_background();
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(problem) => failed(&problem),
    }
}

fn failed(problem: &str) -> ExitCode {
    eprintln!("{problem}");
    ExitCode::FAILURE
}

async fn run(settings: Settings) -> Result<(), String> {
    let options = settings.options()?;
    let started = Box::pin(Server::start(options)).await;
    let (server, requests) = started.map_err(|e| e.to_string())?;
    let server = Arc::new(server);
    println!("Ardios sync server {} is ready.", server.address().server);
    println!("Add a device with: ardios-sync-server invite");
    let control = control::listen(&settings.control(), Arc::clone(&server), requests)?;
    tokio::select! {
        () = control => {}
        () = asked_to_stop() => {}
    }
    server.stop().await;
    std::fs::remove_file(settings.control()).ok();
    Ok(())
}

async fn asked_to_stop() {
    use tokio::signal::unix::{SignalKind, signal};
    let Ok(mut terminate) = signal(SignalKind::terminate()) else {
        return std::future::pending().await;
    };
    tokio::select! {
        _ = terminate.recv() => {}
        _ = tokio::signal::ctrl_c() => {}
    }
}

async fn invite(settings: &Settings) -> Result<(), String> {
    let mut line = control::Line::open(&settings.control()).await?;
    line.ask(&Ask::Invite).await?;
    let mut typed = BufReader::new(tokio::io::stdin()).lines();
    loop {
        match line.tell().await? {
            Tell::Invitation(code) => {
                let short = Invitation::decode(&code).map_err(|e| e.to_string())?;
                println!("{}", qr(&short.encode_short())?);
                println!("In Ardios: Settings › Sync › Use My Own Server, then scan this code.");
                println!("Or paste this. It works once, for 2 minutes:\n\n{code}\n");
            }
            Tell::Asking { name, code } => {
                println!("“{name}” wants to sync. It should be showing {code}.");
                println!("Type yes only if the codes match:");
                let said = typed.next_line().await.ok().flatten().unwrap_or_default();
                let matches = said.trim().eq_ignore_ascii_case("yes");
                line.ask(&if matches { Ask::Approve } else { Ask::Decline })
                    .await?;
            }
            Tell::Done => {
                println!("Done.");
                return Ok(());
            }
            Tell::Failed(problem) => return Err(problem),
            Tell::Devices(_) => return Err(LinkError::Malformed.to_string()),
        }
    }
}

async fn devices(settings: &Settings) -> Result<(), String> {
    let mut line = control::Line::open(&settings.control()).await?;
    line.ask(&Ask::Devices).await?;
    match line.tell().await? {
        Tell::Devices(devices) if devices.is_empty() => println!("No devices yet."),
        Tell::Devices(devices) => {
            for (id, name) in devices {
                println!("{id}  {name}");
            }
        }
        Tell::Failed(problem) => return Err(problem),
        _ => return Err(LinkError::Malformed.to_string()),
    }
    Ok(())
}

async fn remove(settings: &Settings, device: String) -> Result<(), String> {
    let mut line = control::Line::open(&settings.control()).await?;
    line.ask(&Ask::Remove(device)).await?;
    match line.tell().await? {
        Tell::Done => {
            println!("Removed. That device can't sync any more.");
            Ok(())
        }
        Tell::Failed(problem) => Err(problem),
        _ => Err(LinkError::Malformed.to_string()),
    }
}

fn qr(text: &str) -> Result<String, String> {
    use qrcodegen::{QrCode, QrCodeEcc};
    let code = QrCode::encode_text(text, QrCodeEcc::Low).map_err(|e| e.to_string())?;
    let edge = 2;
    let mut drawn = String::from("\x1b[30;107m");
    let mut y = -edge;
    while y < code.size() + edge {
        for x in -edge..code.size() + edge {
            drawn.push(match (code.get_module(x, y), code.get_module(x, y + 1)) {
                (true, true) => '█',
                (true, false) => '▀',
                (false, true) => '▄',
                (false, false) => ' ',
            });
        }
        drawn.push_str("\x1b[0m\n\x1b[30;107m");
        y += 2;
    }
    drawn.push_str("\x1b[0m");
    Ok(drawn)
}
