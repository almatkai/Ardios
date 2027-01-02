use ardios_sync_link::{PairingRequest, Server};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::unix::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::{Mutex, mpsc};
use tokio::time::timeout;
use zeroize::Zeroizing;

const LONGEST_LINE: u64 = 64 * 1024;
const INVITATION_WAIT: Duration = Duration::from_secs(125);

#[derive(Serialize, Deserialize)]
pub enum Ask {
    Invite,
    Approve,
    Decline,
    Devices,
    Remove(String),
}

#[derive(Serialize, Deserialize)]
pub enum Tell {
    Invitation(String),
    Asking { name: String, code: String },
    Devices(Vec<(String, String)>),
    Done,
    Failed(String),
}

pub struct Line {
    read: BufReader<OwnedReadHalf>,
    write: OwnedWriteHalf,
}

impl Line {
    fn over(stream: UnixStream) -> Line {
        let (read, write) = stream.into_split();
        Line {
            read: BufReader::new(read),
            write,
        }
    }

    pub async fn open(path: &Path) -> Result<Line, String> {
        UnixStream::connect(path)
            .await
            .map(Line::over)
            .map_err(|_| "The server isn't running. Start it with: ardios-sync-server run".into())
    }

    async fn send<T: Serialize>(&mut self, message: &T) -> Result<(), String> {
        let mut line = serde_json::to_vec(message).map_err(|e| e.to_string())?;
        line.push(b'\n');
        self.write.write_all(&line).await.map_err(|e| e.to_string())
    }

    async fn receive<T: DeserializeOwned>(&mut self) -> Result<T, String> {
        let mut line = Vec::new();
        (&mut self.read)
            .take(LONGEST_LINE)
            .read_until(b'\n', &mut line)
            .await
            .map_err(|e| e.to_string())?;
        serde_json::from_slice(&line).map_err(|_| "The server stopped answering.".into())
    }

    pub async fn ask(&mut self, ask: &Ask) -> Result<(), String> {
        self.send(ask).await
    }

    pub async fn tell(&mut self) -> Result<Tell, String> {
        self.receive().await
    }
}

pub fn listen(
    path: &Path,
    server: Arc<Server>,
    requests: mpsc::Receiver<PairingRequest>,
) -> Result<impl Future<Output = ()> + use<>, String> {
    std::fs::remove_file(path).ok();
    let listener = UnixListener::bind(path).map_err(|e| e.to_string())?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))
        .map_err(|e| e.to_string())?;
    let requests = Arc::new(Mutex::new(requests));
    Ok(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let (server, requests) = (Arc::clone(&server), Arc::clone(&requests));
            tokio::spawn(async move {
                let mut line = Line::over(stream);
                let told = match serve(&mut line, &server, &requests).await {
                    Ok(told) => told,
                    Err(problem) => Tell::Failed(problem),
                };
                line.send(&told).await.ok();
            });
        }
    })
}

async fn serve(
    line: &mut Line,
    server: &Server,
    requests: &Mutex<mpsc::Receiver<PairingRequest>>,
) -> Result<Tell, String> {
    match line.receive().await? {
        Ask::Devices => Ok(Tell::Devices(
            server
                .devices()
                .into_iter()
                .map(|(id, device)| (id, device.name))
                .collect(),
        )),
        Ask::Remove(device) => {
            if !server.devices().iter().any(|(id, _)| *id == device) {
                return Err("There's no device with that id.".into());
            }
            server.remove(&device).map_err(|e| e.to_string())?;
            Ok(Tell::Done)
        }
        Ask::Invite => {
            let mut requests = requests
                .try_lock()
                .map_err(|_| "Another invitation is open. Finish that one first.")?;
            while requests.try_recv().is_ok() {}
            let invited = invite(line, server, &mut requests).await;
            server.withdraw_invitation();
            invited
        }
        Ask::Approve | Ask::Decline => Err("Nothing is waiting for an answer.".into()),
    }
}

async fn invite(
    line: &mut Line,
    server: &Server,
    requests: &mut mpsc::Receiver<PairingRequest>,
) -> Result<Tell, String> {
    let code = server.invite().encode();
    line.send(&Tell::Invitation(code.to_string())).await?;
    let asked = tokio::select! {
        asked = timeout(INVITATION_WAIT, requests.recv()) => asked,
        _ = line.read.fill_buf() => return Err("Cancelled.".into()),
    };
    let request = asked
        .ok()
        .flatten()
        .ok_or("Nobody used the invitation in time.")?;
    let asking = Tell::Asking {
        name: request.name.clone(),
        code: request.code.clone(),
    };
    line.send(&asking).await?;
    match line.receive().await? {
        Ask::Approve if request.approve(Zeroizing::new(Vec::new())) => Ok(Tell::Done),
        Ask::Approve => Err("That device stopped waiting. Invite it again.".into()),
        _ => Err("Turned down. Nothing was added.".into()),
    }
}
