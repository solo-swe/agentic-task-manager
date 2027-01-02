use clap::Subcommand;

use super::{
    Body, Context, Error, Result, ReviewStore, WorkingFolder, print_json, reference, reviews,
    reviews_reached, summary_line, text_of,
};

/// The commands that decide a review (in `atm review`'s list, ATM-711).
#[derive(Debug, Subcommand)]
pub enum DecideCommand {
    /// A reviewer's verdict: approve (once every top-level comment is resolved), request changes, or a comment on the
    /// whole.
    Submit {
        review: String,
        #[arg(long, conflicts_with_all = ["request_changes", "comment"])]
        approve: bool,
        #[arg(long, conflicts_with = "comment")]
        request_changes: bool,
        #[arg(long)]
        comment: bool,
        #[command(flatten)]
        body: Body,
        #[arg(long, value_name = "REASON")]
        override_rules: Option<String>,
        #[arg(long)]
        agent: Option<String>,
    },
    /// End a review without approval.
    Close {
        review: String,
        #[arg(long)]
        reason: String,
        #[arg(long)]
        reject_tasks: bool,
        #[arg(long)]
        agent: Option<String>,
    },
    /// Open an approved or closed review again, with why: it waits on its reviewers, its tasks back in review. A
    /// person's: an agent reopens one with its next round (`atm review round`).
    Reopen {
        review: String,
        #[arg(long)]
        reason: String,
        #[arg(long)]
        agent: Option<String>,
    },
}

pub(super) fn run(command: DecideCommand, ctx: Context, folder: &mut WorkingFolder) -> Result<u8> {
    reviews_reached(folder)?;
    let cwd = folder.path();
    match command {
        DecideCommand::Submit {
            review,
            approve,
            request_changes,
            comment,
            body,
            override_rules,
            agent,
        } => {
            use atm_lib::review_requests::{Decision, DecisionKind, RulesOverride};
            let decision = match (approve, request_changes, comment) {
                (true, _, _) => DecisionKind::Approve,
                (_, true, _) => DecisionKind::RequestChanges,
                (_, _, true) => DecisionKind::Comment,
                _ => {
                    return Err(Error::Invalid(
                        "submit with --approve, --request-changes or --comment".into(),
                    ));
                }
            };
            let project = folder.project_as(agent.as_deref())?;
            let text = if body.body.is_some() || body.body_file.is_some() {
                Some(text_of(body, cwd)?)
            } else {
                None
            };
            reviews::store(project)?.review(&reference(&review))?;
            if ctx.dry(&format!("submit on {review}")) {
                return Ok(0);
            }
            let header = atm_lib::review_requests::submit_decision(
                project,
                &reference(&review),
                &Decision {
                    decision,
                    body: text,
                    override_rules: override_rules.map(|reason| RulesOverride { reason }),
                },
            )?;
            if ctx.json {
                print_json(&header);
            } else {
                say!(project, "{}", summary_line(&header));
            }
        }
        DecideCommand::Close {
            review,
            reason,
            reject_tasks,
            agent,
        } => {
            let project = folder.project_as(agent.as_deref())?;
            reviews::store(project)?.review(&reference(&review))?;
            if ctx.dry(&format!("close {review}")) {
                return Ok(0);
            }
            let header = atm_lib::review_requests::close_review(
                project,
                &reference(&review),
                &atm_lib::review_requests::ReviewClosing {
                    status: atm_lib::reviews::Status::Closed,
                    reason,
                    reject_tasks,
                    skip_tasks: false,
                },
            )?;
            if ctx.json {
                print_json(&header);
            } else {
                say!(project, "{}", summary_line(&header));
            }
        }
        DecideCommand::Reopen {
            review,
            reason,
            agent,
        } => {
            let project = folder.project_as(agent.as_deref())?;
            reviews::store(project)?.review(&reference(&review))?;
            if ctx.dry(&format!("reopen {review}")) {
                return Ok(0);
            }
            let header = atm_lib::review_requests::reopen_review(
                project,
                &reference(&review),
                &atm_lib::review_requests::ReviewReopening { reason },
            )?;
            if ctx.json {
                print_json(&header);
            } else {
                say!(project, "{}", summary_line(&header));
            }
        }
    }
    Ok(0)
}
