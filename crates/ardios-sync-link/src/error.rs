use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(rename_all = "snake_case")]
pub enum LinkError {
    #[error("that item isn't on the sync server")]
    Missing,
    #[error("that item is already on the sync server")]
    Exists,
    #[error("that sync file is too large")]
    TooLarge,
    #[error("the sync server is full")]
    Full,
    #[error("the sync server doesn't allow that")]
    Forbidden,
    #[error("the sync server couldn't use its storage")]
    Storage,
    #[error("this device is no longer allowed on the sync server")]
    Removed,
    #[error("the sync server can't be reached")]
    Unreachable,
    #[error("that invitation isn't valid")]
    BadInvitation,
    #[error("that invitation has expired or was already used")]
    Expired,
    #[error("the request to connect was turned down")]
    Declined,
    #[error("the sync server sent an answer Ardios can't read")]
    Malformed,
    #[error("the sync operation was cancelled")]
    Cancelled,
}
