//! What a watch counts as a change: anything but a read.

use super::*;
use notify::event::{AccessKind, CreateKind, DataChange, EventKind, ModifyKind, RemoveKind};

#[test]
fn a_file_read_is_no_change_and_anything_written_is() {
    // (kind, a change)
    for (kind, change) in [
        (EventKind::Access(AccessKind::Read), false),
        (EventKind::Access(AccessKind::Any), false),
        (EventKind::Create(CreateKind::File), true),
        (
            EventKind::Modify(ModifyKind::Data(DataChange::Content)),
            true,
        ),
        (EventKind::Remove(RemoveKind::Folder), true),
        (EventKind::Any, true),
        (EventKind::Other, true),
    ] {
        assert_eq!(is_change(&notify::Event::new(kind)), change, "{kind:?}");
    }
}
