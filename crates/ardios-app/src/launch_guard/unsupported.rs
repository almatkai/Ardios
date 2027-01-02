use ardios_state::DataDir;
use ardios_state::launch_rescue::GuardNote;

pub(crate) fn note(_: &DataDir) -> Option<GuardNote> {
    None
}
