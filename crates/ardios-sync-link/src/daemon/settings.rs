use ardios_sync_link::{Reach, SecretKey, ServerOptions};
use std::io::{ErrorKind, Write};
use std::net::SocketAddr;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use zeroize::Zeroizing;

const PORT: u16 = 4717;
const QUOTA_GB: u64 = 20;
const GB: u64 = 1024 * 1024 * 1024;

#[derive(Debug, PartialEq, Eq)]
pub struct Settings {
    data: PathBuf,
    port: u16,
    quota: u64,
    reach: Reach,
    public: Vec<SocketAddr>,
}

impl Settings {
    pub fn read(read: impl Fn(&str) -> Option<String>) -> Result<Settings, String> {
        let value = |name: &str| {
            read(&format!("ARDIOS_SYNC_{name}"))
                .map(|v| v.trim().to_owned())
                .filter(|v| !v.is_empty())
        };
        let port = value("PORT").map_or(Ok(PORT), |v| v.parse());
        let quota = value("QUOTA_GB").map_or(Ok(QUOTA_GB), |v| v.parse::<u64>());
        let reach = match value("RELAY").as_deref() {
            None | Some("default") => Reach::Anywhere,
            Some("off") => Reach::Nearby,
            Some(urls) => Reach::Through(urls.split(',').map(|u| u.trim().to_owned()).collect()),
        };
        let public: Result<Vec<SocketAddr>, _> = value("PUBLIC")
            .iter()
            .flat_map(|v| v.split(','))
            .map(|v| v.trim().parse())
            .collect();
        Ok(Settings {
            data: PathBuf::from(value("DATA").unwrap_or_else(|| "/data".into())),
            port: port.map_err(|_| "ARDIOS_SYNC_PORT isn't a port number.")?,
            quota: quota
                .map_err(|_| "ARDIOS_SYNC_QUOTA_GB isn't a whole number.")?
                .saturating_mul(GB),
            reach,
            public: public.map_err(|_| "ARDIOS_SYNC_PUBLIC has to look like 203.0.113.7:4717.")?,
        })
    }

    pub fn control(&self) -> PathBuf {
        self.data.join("control.sock")
    }

    pub fn options(&self) -> Result<ServerOptions, String> {
        let folder = self.data.join("files");
        for path in [&self.data, &folder] {
            private_folder(path).map_err(|e| format!("Can't use {}: {e}", path.display()))?;
        }
        Ok(ServerOptions {
            chain: None,
            key: key(&self.data.join("server.key"))?,
            folder,
            devices: self.data.join("devices.json"),
            port: self.port,
            quota: Some(self.quota),
            reach: self.reach.clone(),
            public: self.public.clone(),
        })
    }
}

fn private_folder(path: &Path) -> std::io::Result<()> {
    let made = std::fs::DirBuilder::new().mode(0o700).create(path);
    match made {
        Err(error) if error.kind() != ErrorKind::AlreadyExists => Err(error),
        _ => std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700)),
    }
}

fn key(path: &Path) -> Result<SecretKey, String> {
    let unusable = |why: &str| format!("Can't use {}: {why}", path.display());
    match std::fs::read(path).map(Zeroizing::new) {
        Ok(bytes) => {
            let bytes: &[u8; 32] = bytes
                .as_slice()
                .try_into()
                .map_err(|_| unusable("it isn't a server key"))?;
            Ok(SecretKey::from_bytes(bytes))
        }
        Err(error) if error.kind() == ErrorKind::NotFound => {
            let key = SecretKey::generate();
            std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(path)
                .and_then(|mut file| {
                    file.write_all(&*Zeroizing::new(key.to_bytes()))?;
                    file.sync_all()
                })
                .map_err(|e| unusable(&e.to_string()))?;
            Ok(key)
        }
        Err(error) => Err(unusable(&error.to_string())),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn settings_have_safe_defaults_and_refuse_nonsense() {
        let settings = Settings::read(|_| None).unwrap();
        assert_eq!(settings.port, PORT);
        assert_eq!(settings.quota, QUOTA_GB * GB);
        assert_eq!(settings.reach, Reach::Anywhere);
        let off = Settings::read(|name| (name == "ARDIOS_SYNC_RELAY").then(|| "off".into()));
        assert_eq!(off.unwrap().reach, Reach::Nearby);
        for name in ["PORT", "QUOTA_GB", "PUBLIC"] {
            let full = format!("ARDIOS_SYNC_{name}");
            assert!(Settings::read(|asked| (asked == full).then(|| "nonsense".into())).is_err());
        }
    }

    #[test]
    fn the_key_stays_the_same_and_private() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("server.key");
        let first = key(&path).unwrap();
        assert_eq!(first.to_bytes(), key(&path).unwrap().to_bytes());
        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        std::fs::write(&path, b"short").unwrap();
        assert!(key(&path).is_err());
    }
}
