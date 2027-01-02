pub use ardios_state::sync_api::*;
use ardios_state::{ProfileId, TabId};
use gpui::Image;
use std::sync::Arc;

#[derive(Clone)]
pub struct PhraseText(pub String);

impl std::fmt::Debug for PhraseText {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PhraseText(..)")
    }
}

#[derive(Clone, Debug)]
pub enum SyncAction {
    TurnOn {
        folder: String,
    },
    EnterPhrase {
        folder: String,
        phrase: PhraseText,
    },
    Stop {
        delete_data: bool,
    },
    SyncNow,
    ChooseFolder,
    ChooseGoogleDrive {
        cleanup: bool,
    },
    SetFolder(String),
    FolderInfo(Option<String>),
    AddRemoteProfile(String),
    RemoveRemoteProfile(String),
    RemoveDevice(String),
    RecoveryWords,
    RecoveryQrCode,
    RecoveryKitPreview {
        width: f32,
    },
    SaveRecoveryKit {
        text: bool,
    },
    CopyRecoveryKit,
    ShareRecoveryKit,
    CopyRecoveryPhrase,
    RevealFolder(String),
    OpenCloudSettings,
    SendTab {
        tab: TabId,
        device: String,
    },
    OpenRemoteTab {
        window: ardios_state::WindowId,
        profile: ProfileId,
        device: String,
        url: String,
    },
    AddSharedFolder {
        window: ardios_state::WindowId,
    },
    ShareFolder {
        window: ardios_state::WindowId,
        group: ardios_state::GroupId,
    },
    RevealSharedFolder {
        group: ardios_state::GroupId,
    },
    StopSyncingFolder {
        group: ardios_state::GroupId,
    },
    RecreateFolder,
    Link(LinkAction),
    JoinServer(PhraseText),
    FinishJoining,
    CancelJoining,
}

#[derive(Clone, PartialEq, Eq)]
pub enum LinkAction {
    Look,
    Invite,
    Withdraw,
    Copy,
    Approve(String),
    Decline,
    Remove(String),
    TurnOff,
}

impl std::fmt::Debug for LinkAction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            LinkAction::Look => "Look",
            LinkAction::Invite => "Invite",
            LinkAction::Withdraw => "Withdraw",
            LinkAction::Copy => "Copy",
            LinkAction::Approve(_) => "Approve",
            LinkAction::Decline => "Decline",
            LinkAction::Remove(_) => "Remove",
            LinkAction::TurnOff => "TurnOff",
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkDevice {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkAsking {
    pub name: String,
    pub code: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LinkView {
    pub on: bool,
    pub devices: Vec<LinkDevice>,
    pub asking: Option<LinkAsking>,
    pub seconds_left: Option<u64>,
    pub problem: Option<String>,
}

#[derive(Clone, Debug)]
pub enum SyncAnswer {
    Done,
    Failed(String),
    Phrase(Result<(), PhraseProblem>),
    Path(Option<String>),
    Words(Option<Vec<String>>),
    Image(Option<Arc<Image>>),
    Folder(Option<FolderInfo>),
    Flag(bool),
    Recreated(FolderRecreateResult),
    Link(LinkView),
    Digits(String),
}

pub type SyncReply = futures::channel::oneshot::Receiver<SyncAnswer>;

pub fn answered(answer: SyncAnswer) -> SyncReply {
    let (sender, reply) = futures::channel::oneshot::channel();
    let _ = sender.send(answer);
    reply
}
