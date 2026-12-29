use super::{BlockCause, BlockedOn, Command, NoteText, SkipResolution, StatusCommand};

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
