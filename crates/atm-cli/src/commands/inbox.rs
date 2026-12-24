use std::path::Path;

use atm_common::inbox::{ChangedItem, InboxItem, InboxState, ItemReference, ReplyKind, ShownItem};
use atm_common::search::SearchText;
use atm_common::{Error, Instant, ProjectKey, ProjectReference, Result};
use atm_lib::Project;
use atm_lib::inbox;
use clap::{Args, Subcommand};
use serde::Serialize;

use super::{Context, WorkingFolder, print_json};

/// An item's text: given, or from a file.
#[derive(Debug, Args, Default)]
pub struct Text {
    #[arg(conflicts_with = "text_file")]
    text: Option<String>,
    #[arg(long, value_name = "FILE")]
    text_file: Option<String>,
}

/// What a reply is: one of a note, a question, or an answer to question `r<n>`.
#[derive(Debug, Args)]
#[group(required = true, multiple = false)]
pub struct ReplyKindArg {
    #[arg(long)]
    note: bool,
    #[arg(long)]
    question: bool,
    #[arg(long, value_name = "r<n>")]
    answer: Option<String>,
}

/// `atm inbox list`'s options: of which state, the archive's, of which project, only whose, matching what.
#[derive(Debug, Args)]
pub struct ListArgs {
    #[arg(long, value_parser = ["created", "discarded", "injected", "all"])]
    state: Option<String>,
    #[arg(long)]
    archived: bool,
    #[arg(long, value_name = "KEY")]
    project: Option<String>,
    #[arg(long)]
    mine: bool,
    #[arg(long, value_name = "TEXT", value_parser = super::task::search_text)]
    search: Option<SearchText>,
    #[arg(long)]
    agent: Option<String>,
}

/// The inbox commands.
#[derive(Debug, Subcommand)]
pub enum InboxCommand {
    /// Note something for later: a new open item (to this project's, a person only; to another's, an agent too)
    Add {
        #[command(flatten)]
        text: Text,
        #[arg(long)]
        agent: Option<String>,
        #[arg(long, value_name = "KEY")]
        project: Option<String>,
    },
    /// Change an open item's text (a person only)
    Edit {
        item: String,
        #[command(flatten)]
        text: Text,
        #[arg(long)]
        agent: Option<String>,
    },
    /// The items: the open ones, newest first; --state for others, --archived for the archive's
    List(ListArgs),
    /// An item in full: its text, state, and what became of it (its tasks' statuses once injected)
    Show {
        item: String,
        #[arg(long, value_name = "KEY")]
        project: Option<String>,
    },
    /// Discard an open item, saying why (on the user's word, for an agent)
    Discard {
        item: String,
        #[arg(long)]
        reason: String,
        #[arg(long)]
        agent: Option<String>,
    },
    /// Record the tasks an open item became: the item injected, each task's `from` naming it. Final
    Inject {
        item: String,
        #[arg(long = "task", value_name = "KEY", required = true)]
        tasks: Vec<String>,
        #[arg(long, conflicts_with = "note_file")]
        note: Option<String>,
        #[arg(long, value_name = "FILE")]
        note_file: Option<String>,
        #[arg(long)]
        agent: Option<String>,
    },
    /// Reply on an item (docs/inbox-replies-design.md): a note, a question to its requester, or an answer to one
    Reply {
        item: String,
        #[command(flatten)]
        kind: ReplyKindArg,
        #[arg(long, conflicts_with = "body_file")]
        body: Option<String>,
        #[arg(long, value_name = "FILE")]
        body_file: Option<String>,
        #[arg(long, value_name = "KEY")]
        project: Option<String>,
        #[arg(long)]
        agent: Option<String>,
    },
    /// Bring a discarded item back to open (a person only)
    Restore {
        item: String,
        #[arg(long)]
        agent: Option<String>,
    },
}

fn text_of(text: Text, cwd: &Path) -> Result<String> {
    match (text.text, text.text_file) {
        (Some(text), _) => Ok(text),
        (None, Some(file)) => crate::option_file::read_option_file(cwd, "text-file", &file),
        (None, None) => Err(Error::Invalid(
            "give the text, or --text-file with it".into(),
        )),
    }
}

fn title(item: &InboxItem) -> String {
    let first = item
        .text()
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or_default();
    let mut title: String = first.chars().take(80).collect();
    if first.chars().count() > 80 {
        title.push('…');
    }
    title
}

fn or_blank(value: Option<impl std::fmt::Display>) -> String {
    value.map(|v| v.to_string()).unwrap_or_default()
}

fn task_keys(item: &InboxItem) -> String {
    item.tasks()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}

fn tasks_line(shown: &ShownItem) -> String {
    let said = |s: &atm_common::inbox::TaskState| {
        if s.found() {
            format!("{} ({})", s.key(), or_blank(s.status()))
        } else {
            format!("{} (not found)", s.key())
        }
    };
    let states = shown.task_states.iter().flatten();
    states.map(said).collect::<Vec<_>>().join(", ")
}

fn line(shown: &ShownItem) -> String {
    let item = &shown.item;
    let state = item.state();
    let outcome = match state {
        InboxState::Discarded => format!(" · {}", item.reason().unwrap_or_default()),
        InboxState::Injected => format!(" → {}", tasks_line(shown)),
        InboxState::Created => String::new(),
    };
    let state = state.as_str();
    let replies = item.reply_count();
    let open = item.open_questions().len();
    let thread = if item.waits_on_requester() {
        format!(
            " · {open} question{} waiting on the requester",
            if open == 1 { "" } else { "s" }
        )
    } else if replies > 0 {
        format!(
            " · {replies} repl{}",
            if replies == 1 { "y" } else { "ies" }
        )
    } else {
        String::new()
    };
    format!("{}  {state}  {}{outcome}{thread}", shown.key(), title(item))
}

fn print_thread(project: &Project, item: &InboxItem) {
    for reply in item.thread() {
        let kind = match reply.kind {
            Some(ReplyKind::Answer) => {
                format!("answer to {}", or_blank(reply.answers.as_ref()))
            }
            Some(ReplyKind::Question) if reply.open => "question (open)".into(),
            Some(kind) => kind.as_str().to_string(),
            None => String::new(),
        };
        let from = match &reply.from_project {
            None => String::new(),
            Some(project) => format!(", from {project}"),
        };
        say!(
            project,
            "  {}  {kind} · {}{from} · {}",
            or_blank(reply.id.as_ref()),
            or_blank(reply.by.as_ref()),
            time_text(reply.at)
        );
        for text in reply.body.lines() {
            say!(project, "      {text}");
        }
    }
}

fn time_text(at: Option<Instant>) -> String {
    at.map(|at| at.to_string()).unwrap_or_default()
}

fn other_project(here: &Project, name: &ProjectReference) -> Result<Project> {
    atm_lib::foreign::registered_project(here, name)
}

fn item_and_project<'a>(
    item: &'a str,
    project: Option<&'a str>,
    here: Option<&ProjectKey>,
) -> Result<(&'a str, ItemReference, Option<ProjectReference>)> {
    let elsewhere = match item.split_once(':') {
        Some((key, id)) if !key.trim().is_empty() => Some((ProjectReference::parse(key)?, id)),
        _ => match ItemReference::parse(item) {
            Some(ItemReference { key: Some(key), .. })
                if project.is_some() || !here.is_some_and(|h| h.is_named(key.as_str())) =>
            {
                Some((ProjectReference::Key(key), item))
            }
            _ => None,
        },
    };
    match elsewhere {
        Some((key, id)) => {
            if project.is_some_and(|p| !p.eq_ignore_ascii_case(key.as_str())) {
                return Err(Error::Invalid(format!(
                    "{item} names the project {key}, and --project another: give one"
                )));
            }
            Ok((id, inbox::item_reference(id)?, Some(key)))
        }
        None => Ok((
            item,
            inbox::item_reference(item)?,
            project.map(ProjectReference::parse).transpose()?,
        )),
    }
}

fn report(project: &Project, ctx: Context, item: &ChangedItem, did: &str) {
    if ctx.json {
        print_json(item);
    } else {
        say!(project, "{}: {did}", item.key());
    }
}

fn list(ctx: Context, folder: &mut WorkingFolder, of: &ListArgs) -> Result<()> {
    let listing = inbox::listing_of(of.state.as_deref())?;
    let who = folder.actor(of.agent.as_deref())?;
    let here = folder.project()?;
    let from = match of.project {
        Some(_) => Some(inbox::project_name(here)?),
        None => None,
    };
    let there;
    let project = match &of.project {
        None => &*here,
        Some(name) => {
            there = other_project(here, &ProjectReference::parse(name)?)?;
            &there
        }
    };
    let mut listed = match &of.search {
        Some(text) => inbox::search(project, listing, of.archived, text)?,
        None => inbox::list(project, listing, of.archived)?,
    };
    if of.mine {
        listed = inbox::added_by(listed, &who, from.as_ref());
    }
    let archived = of.archived;
    if ctx.json {
        print_json(&InboxListing {
            items: &listed.items,
            created: listed.created,
            discarded: listed.discarded,
            injected: listed.injected,
            archived,
        });
        return Ok(());
    }
    for item in &listed.items {
        say!(project, "{}", line(item));
    }
    let total = listed.created + listed.discarded + listed.injected;
    let place = match (&of.search, archived) {
        (Some(text), true) => format!("archived matching {:?}", text.as_str()),
        (Some(text), false) => format!("in the inbox matching {:?}", text.as_str()),
        (None, true) => "archived".to_string(),
        (None, false) => "in the inbox".to_string(),
    };
    say!(
        project,
        "{total} item{} {place}: {} open, {} discarded, {} injected",
        if total == 1 { "" } else { "s" },
        listed.created,
        listed.discarded,
        listed.injected,
    );
    Ok(())
}

fn show(ctx: Context, folder: &mut WorkingFolder, item: &str, project: Option<&str>) -> Result<()> {
    let here = folder.project()?;
    let key = inbox::key_of(here)?;
    let (_, id, project) = item_and_project(item, project, key.as_ref())?;
    let there;
    let project: &Project = match project {
        None => here,
        Some(name) => {
            there = other_project(here, &name)?;
            &there
        }
    };
    let shown = inbox::show(project, &id)?;
    if ctx.json {
        print_json(&shown);
        return Ok(());
    }
    let item = &shown.item;
    say!(project, "{}", line(&shown));
    say!(
        project,
        "  created {} by {}{}",
        time_text(item.created_at()),
        or_blank(item.created_by()),
        match item.from_project() {
            None => String::new(),
            Some(from) => format!(", from {from}"),
        }
    );
    if let Some(decided_at) = item.decided_at() {
        say!(
            project,
            "  decided {decided_at} by {}",
            or_blank(item.decided_by())
        );
    }
    for state in shown.task_states.iter().flatten() {
        if state.found() {
            say!(
                project,
                "  {}  {}  {}{}",
                state.key(),
                or_blank(state.status()),
                state.name().unwrap_or_default(),
                if state.archived() { " (archived)" } else { "" }
            );
        } else {
            say!(project, "  {}  not found", state.key());
        }
    }
    println!();
    for text in item.text().lines() {
        say!(project, "  {text}");
    }
    if item.reply_count() > 0 {
        println!();
        print_thread(project, item);
    }
    Ok(())
}

fn body_of(body: Option<String>, file: Option<String>, cwd: &Path, option: &str) -> Result<String> {
    match (body, file) {
        (Some(body), _) => Ok(body),
        (None, Some(file)) => crate::option_file::read_option_file(cwd, option, &file),
        (None, None) => Err(Error::Invalid(format!(
            "give the reply's text: --body, or --{option} with it"
        ))),
    }
}

struct ReplyTo {
    item: String,
    kind: ReplyKindArg,
    body: String,
    project: Option<String>,
    agent: Option<String>,
}

fn reply(ctx: Context, folder: &mut WorkingFolder, to: &ReplyTo) -> Result<()> {
    let actor = folder.actor(to.agent.as_deref())?;
    let here_key = inbox::key_of(folder.project()?)?;
    let (id, reference, project) =
        item_and_project(&to.item, to.project.as_deref(), here_key.as_ref())?;
    let (kind, answers) = match (&to.kind.answer, to.kind.question) {
        (Some(question), _) => (
            atm_common::inbox::ReplyKind::Answer,
            Some(question.as_str()),
        ),
        (None, true) => (atm_common::inbox::ReplyKind::Question, None),
        (None, false) => (atm_common::inbox::ReplyKind::Note, None),
    };
    let answers = inbox::answered_question(answers)?;
    let mut there;
    let (target, from) = match project {
        None => (folder.project_as(to.agent.as_deref())?, None),
        Some(name) => {
            let here = folder.project()?;
            let from = inbox::project_name(here)?;
            there = other_project(here, &name)?.with_actor(Some(actor));
            (&mut there, Some(from))
        }
    };
    if ctx.dry(&format!("reply on {id} ({})", kind.as_str())) {
        return Ok(());
    }
    let reply = inbox::reply(
        target,
        &reference,
        kind,
        answers.as_ref(),
        &to.body,
        from.as_ref(),
    )?;
    if ctx.json {
        print_json(&reply);
    } else {
        say!(
            target,
            "{}: {} {}",
            id.to_ascii_uppercase(),
            reply.id,
            match kind {
                atm_common::inbox::ReplyKind::Answer => format!(
                    "answers {}",
                    answers.map(|a| a.to_string()).unwrap_or_default()
                ),
                other => other.as_str().to_string(),
            }
        );
    }
    Ok(())
}

#[derive(serde::Serialize)]
struct ItemElsewhere<'a> {
    #[serde(flatten)]
    item: &'a ChangedItem,
    project: &'a str,
}

fn add_elsewhere(
    ctx: Context,
    folder: &mut WorkingFolder,
    name: &str,
    text: Text,
    agent: Option<&str>,
) -> Result<()> {
    let text = text_of(text, folder.path())?;
    let actor = folder.actor(agent)?;
    let here = folder.project()?;
    let from = inbox::project_name(here)?;
    let mut there = other_project(here, &ProjectReference::parse(name)?)?.with_actor(Some(actor));
    let to = inbox::project_name(&there)?;
    if ctx.dry(&format!("add an item to {to}'s inbox, from {from}")) {
        return Ok(());
    }
    let item = inbox::add(&mut there, &text, Some(&from))?;
    if ctx.json {
        print_json(&ItemElsewhere {
            item: &item,
            project: to.as_str(),
        });
    } else {
        say!(
            there,
            "{}: added to {to}'s inbox · {}",
            item.key(),
            title(&item.item)
        );
    }
    Ok(())
}

fn inject(
    ctx: Context,
    folder: &mut WorkingFolder,
    item: &str,
    tasks: &[String],
    note: Option<&str>,
    agent: Option<&str>,
) -> Result<()> {
    if ctx.dry(&format!("record that {item} became {}", tasks.join(", "))) {
        return Ok(());
    }
    let project = folder.project_as(agent)?;
    let item = inbox::item_reference(item)?;
    let tasks = tasks
        .iter()
        .map(|t| project.working_task(t))
        .collect::<Result<Vec<_>>>()?;
    let item = inbox::inject(project, &item, &tasks, note)?;
    let keys = task_keys(&item.item);
    report(project, ctx, &item, &format!("injected → {keys}"));
    Ok(())
}

fn add(ctx: Context, folder: &mut WorkingFolder, text: Text, agent: Option<&str>) -> Result<()> {
    let text = text_of(text, folder.path())?;
    if ctx.dry("add an item to the inbox") {
        return Ok(());
    }
    let project = folder.project_as(agent)?;
    let item = inbox::add(project, &text, None)?;
    report(
        project,
        ctx,
        &item,
        &format!("added · {}", title(&item.item)),
    );
    Ok(())
}

/// Run an inbox command in `folder`.
///
/// # Errors
/// What atm-lib refuses (an agent adding, an item not open, a task that doesn't exist), and an inbox that can't be
/// read.
pub fn run(command: InboxCommand, ctx: Context, folder: &mut WorkingFolder) -> Result<()> {
    let cwd = folder.path();
    match command {
        InboxCommand::Add {
            text,
            agent,
            project: None,
        } => add(ctx, folder, text, agent.as_deref())?,
        InboxCommand::Add {
            text,
            agent,
            project: Some(name),
        } => add_elsewhere(ctx, folder, &name, text, agent.as_deref())?,
        InboxCommand::Edit { item, text, agent } => {
            let text = text_of(text, cwd)?;
            if ctx.dry(&format!("change {item}'s text")) {
                return Ok(());
            }
            let project = folder.project_as(agent.as_deref())?;
            let item = inbox::edit(project, &inbox::item_reference(&item)?, &text)?;
            report(project, ctx, &item, "text changed");
        }
        InboxCommand::List(args) => list(ctx, folder, &args)?,
        InboxCommand::Show { item, project } => show(ctx, folder, &item, project.as_deref())?,
        InboxCommand::Discard {
            item,
            reason,
            agent,
        } => {
            if ctx.dry(&format!("discard {item}")) {
                return Ok(());
            }
            let project = folder.project_as(agent.as_deref())?;
            let item = inbox::discard(project, &inbox::item_reference(&item)?, &reason)?;
            report(project, ctx, &item, &format!("discarded · {reason}"));
        }
        InboxCommand::Inject {
            item,
            tasks,
            note,
            note_file,
            agent,
        } => {
            let note = match (note, note_file) {
                (None, None) => None,
                (note, file) => Some(body_of(note, file, cwd, "note-file")?),
            };
            inject(
                ctx,
                folder,
                &item,
                &tasks,
                note.as_deref(),
                agent.as_deref(),
            )?;
        }
        InboxCommand::Reply {
            item,
            kind,
            body,
            body_file,
            project,
            agent,
        } => {
            let body = body_of(body, body_file, cwd, "body-file")?;
            let to = ReplyTo {
                item,
                kind,
                body,
                project,
                agent,
            };
            reply(ctx, folder, &to)?;
        }
        InboxCommand::Restore { item, agent } => {
            if ctx.dry(&format!("restore {item}")) {
                return Ok(());
            }
            let project = folder.project_as(agent.as_deref())?;
            let item = inbox::restore(project, &inbox::item_reference(&item)?)?;
            report(project, ctx, &item, "open again");
        }
    }
    Ok(())
}

#[derive(Serialize)]
struct InboxListing<'a, I, N> {
    items: &'a I,
    created: N,
    discarded: N,
    injected: N,
    archived: bool,
}

#[cfg(test)]
mod tests;
