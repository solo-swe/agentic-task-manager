use super::{BlockCause, BlockedOn, Command, NoteText, SkipResolution, StatusCommand};

/// `command` as a test runs it with nothing given: a decision that isn't approved with a reason, a block on the
/// user with one, as each needs.
pub(crate) fn plain(command: Command) -> StatusCommand {
    let why = || NoteText::try_from("why").unwrap();
    match command {
        Command::Start => StatusCommand::Start,
        Command::Review => StatusCommand::Review { note: None },
        Command::Done => StatusCommand::Done {
            note: None,
            commit: None,
        },
        Command::Fail => StatusCommand::Fail { reason: None },
        Command::Release => StatusCommand::Release { handoff: None },
        Command::Approve => StatusCommand::Approve { note: None },
        Command::RequestChanges => StatusCommand::RequestChanges { reason: why() },
        Command::Reject => StatusCommand::Reject { reason: why() },
        Command::Drop => StatusCommand::Drop { handoff: None },
        Command::Block => StatusCommand::Block {
            on: BlockedOn::User,
            cause: BlockCause::new(Vec::new(), Some(why())).unwrap(),
        },
        Command::Unblock => StatusCommand::Unblock {
            answers: Vec::new(),
            handoff: None,
        },
        Command::Reopen => StatusCommand::Reopen { reason: None },
        Command::Skip => StatusCommand::Skip {
            resolution: SkipResolution::WontDo,
            reason: None,
        },
    }
}
