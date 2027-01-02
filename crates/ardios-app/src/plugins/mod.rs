pub mod after_update;
pub use ardios_fs::beneath;
pub mod defaults;
pub mod folders;
pub mod legacy_install;
pub mod official;
pub mod os_fs;
pub mod programs;
pub mod records;
pub mod secrets;
#[cfg(all(test, unix))]
pub(crate) mod test_processes;
pub mod v3;

use ardios_state::WindowId;
use ardios_state::windows::WindowKind;

pub fn eligible(state: &ardios_state::BrowserState, window: &WindowId) -> bool {
    state.window(window.as_str()).is_some_and(|w| {
        matches!(w.kind, WindowKind::Main | WindowKind::LittleArdia) && !w.profile_id.is_incognito()
    })
}
