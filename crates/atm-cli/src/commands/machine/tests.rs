//! `atm machine` and `atm workspace add-project --machine` (ATM-1044) in an atm of memory parts, its machine `box`
//! reached through a fake connection: what each prints in text and JSON, its dry run, what it keeps, and that a
//! refusal or a failed connection keeps nothing. The rules themselves are atm-lib's tests'; reaching a machine for real
//! is atm-api's integration tests'.

use std::sync::Arc;

use atm_common::Result;
use atm_lib::remote::{FakeLinkOpener, FakeMachineLink, LinkState};
use atm_lib::runtime::MemoryRuntime;
use atm_protocol::{Call, HttpBody, HttpHeaders, HttpStatus, Reply};
use serde_json::{Value, json};

use super::super::test_project::{DRY, JSON, TEXT, command, nowhere_folder, printed};
use super::super::workspace::{self, WorkspaceCommand};
use super::{MachineCommand, run};
use crate::commands::{Context, WorkingFolder};

fn reply(status: u16, body: &str) -> Reply {
    Reply::Http {
        status: HttpStatus::new(status).unwrap(),
        headers: HttpHeaders::new(Vec::new()).unwrap(),
        body: HttpBody::new(body.as_bytes().to_vec()).unwrap(),
    }
}

/// `atm service` on `box`: atm 0.50.0, its workspaces `default` (the projects `atm` at `/src/atm` and `lab`, whose
/// folder is gone) and `games` (none)
fn atm_there() -> Arc<FakeMachineLink> {
    Arc::new(FakeMachineLink::answering(|call| {
        let Call::Http { path, .. } = call;
        Ok(match path.as_str() {
            "__atm/whoami" => reply(200, r#"{"atm": true, "version": "0.50.0"}"#),
            "api/v2/workspaces" => reply(
                200,
                r#"{"workspaces": [{"id": "default"}, {"id": "games", "name": "Games"}]}"#,
            ),
            "api/v2/workspaces/default/projects" => reply(
                200,
                r#"{"projects": [{"id": "atm", "name": "ATM", "path": "/src/atm"},
                                 {"id": "lab", "name": "Lab", "path": "/src/lab", "missing": true}]}"#,
            ),
            "api/v2/workspaces/games/projects" => reply(200, r#"{"projects": []}"#),
            _ => reply(404, ""),
        })
    }))
}

/// A folder in an atm whose machine `box` is reached through `link`
fn reaching(link: &Arc<FakeMachineLink>) -> WorkingFolder<'static> {
    let box_id = atm_common::MachineId::parse("box").unwrap();
    let atm = MemoryRuntime::default()
        .reaching(FakeLinkOpener::default().with(&box_id, Arc::clone(link)));
    WorkingFolder::in_runtime(nowhere_folder(), atm.runtime(), None)
}

/// `atm machine <words>` in `f`, the user answering `yes` to each question, which is kept in `asked`: what it printed
/// on stdout and on stderr
fn machine_asked(
    f: &WorkingFolder,
    words: &[&str],
    ctx: Context,
    yes: bool,
    asked: &mut Vec<String>,
) -> Result<(String, String)> {
    let mut confirm = |question: &str| {
        asked.push(question.to_string());
        yes
    };
    let ran = run(command::<MachineCommand>(words), ctx, f, &mut confirm);
    let (out, err) = crate::output::printed();
    ran.map(|()| (out, err))
}

/// `atm machine <words>` in `f`, asking nothing: what it printed on stdout and on stderr
fn machine_told(f: &WorkingFolder, words: &[&str], ctx: Context) -> Result<(String, String)> {
    let mut asked = Vec::new();
    let printed = machine_asked(f, words, ctx, false, &mut asked);
    assert_eq!(asked, Vec::<String>::new());
    printed
}

/// `atm machine <words>` in `f`, asking nothing: what it printed on stdout
fn machine(f: &WorkingFolder, words: &[&str], ctx: Context) -> Result<String> {
    machine_told(f, words, ctx).map(|(out, _)| out)
}

fn machine_json(f: &WorkingFolder, words: &[&str]) -> Value {
    serde_json::from_str(&machine(f, words, JSON).unwrap()).unwrap()
}

fn workspace_cmd(f: &WorkingFolder, words: &[&str], ctx: Context) -> Result<String> {
    workspace::run(command::<WorkspaceCommand>(words), ctx, f)?;
    Ok(printed())
}

/// The IDs of the machines kept
fn kept(f: &WorkingFolder) -> Vec<String> {
    f.runtime()
        .unwrap()
        .machines()
        .list()
        .iter()
        .map(|m| m.id().to_string())
        .collect()
}

/// A folder whose atm keeps `box`, called Build box, at `me@box:2222`
fn with_box(link: &Arc<FakeMachineLink>) -> WorkingFolder<'static> {
    let f = reaching(link);
    machine(
        &f,
        &[
            "add",
            "box",
            "--user",
            "me",
            "--port",
            "2222",
            "--name",
            "Build box",
        ],
        JSON,
    )
    .unwrap();
    f
}

#[test]
fn no_machines_are_listed_at_first() {
    let f = reaching(&atm_there());
    assert_eq!(
        machine(&f, &["list"], TEXT).unwrap(),
        "No machines. `atm machine add <host>` adds one reached over SSH.\n"
    );
    assert_eq!(
        machine_json(&f, &["list"]),
        json!({"machines": [], "uses": []})
    );
}

/// A machine where atm answers is kept, the connection's states told on stderr as they change
#[test]
fn a_machine_is_added_once_atm_answers_there() {
    let link = atm_there();
    let f = reaching(&link);
    let (out, err) = machine_told(&f, &["add", "box", "--name", "Build box"], TEXT).unwrap();
    assert_eq!(
        out,
        "Added Build box (box): atm 0.50.0 answered there. `atm workspace add-project --machine box --all` lists its projects in a workspace.\n"
    );
    assert_eq!(kept(&f), ["box"]);
    // Connected says nothing
    assert_eq!(err, "");
    assert_eq!(
        machine(&f, &["list"], TEXT).unwrap(),
        "box  Build box  ssh  box  in no workspace\n"
    );
}

#[test]
fn its_json_is_the_machine_and_atms_version_there() {
    let f = reaching(&atm_there());
    let added = machine_json(
        &f,
        &[
            "add",
            "box",
            "--user",
            "me",
            "--port",
            "2222",
            "--name",
            "Build box",
        ],
    );
    assert_eq!(added["version"], "0.50.0");
    assert_eq!(added["machine"]["id"], "box");
    assert_eq!(added["machine"]["name"], "Build box");
    assert_eq!(added["machine"]["user"], "me");
    assert_eq!(added["machine"]["port"], 2222);
}

/// A new host key is asked about with its fingerprint, trusted once the user says yes, and the machine kept
#[test]
fn a_new_host_key_is_confirmed_on_the_terminal() {
    let link = atm_there();
    link.set_state(LinkState::HostKeyUnknown {
        fingerprint: "SHA256:abc".into(),
    });
    let f = reaching(&link);
    let mut asked = Vec::new();
    let (out, err) = machine_asked(&f, &["add", "box"], TEXT, true, &mut asked).unwrap();
    assert!(out.starts_with("Added box (box)"), "{out}");
    assert_eq!(
        asked,
        [
            "box's host key isn't known yet. Its fingerprint is SHA256:abc: is it the one box shows (ssh-keygen -lf on its host key)? [y/N] "
        ]
    );
    assert_eq!(link.trusted(), ["SHA256:abc"]);
    assert_eq!(kept(&f), ["box"]);
    assert_eq!(
        err,
        "box's host key isn't known yet: confirm its fingerprint, SHA256:abc\n"
    );
}

#[test]
fn a_host_key_not_confirmed_keeps_nothing() {
    let link = atm_there();
    link.set_state(LinkState::HostKeyUnknown {
        fingerprint: "SHA256:abc".into(),
    });
    let f = reaching(&link);
    let mut asked = Vec::new();
    let refused = machine_asked(&f, &["add", "box"], TEXT, false, &mut asked).unwrap_err();
    assert_eq!(
        refused.to_string(),
        "box's host key wasn't confirmed: nothing was added"
    );
    assert_eq!(asked.len(), 1);
    assert_eq!(link.trusted(), Vec::<String>::new());
    assert_eq!(kept(&f), Vec::<String>::new());
}

/// A tailnet's approval prints the page to open; `--json` prints only the result
#[test]
fn an_approval_prints_its_page_and_json_prints_no_states() {
    let link = atm_there();
    link.set_state(LinkState::AwaitingApproval {
        url: "https://login.tailscale.com/a/xyz".into(),
    });
    let f = reaching(&link);
    let (_, err) = machine_told(&f, &["add", "box"], TEXT).unwrap();
    assert_eq!(
        err,
        "Approve the connection to box in your browser: https://login.tailscale.com/a/xyz\n"
    );
    let f = reaching(&link);
    let (_, err) = machine_told(&f, &["add", "box"], JSON).unwrap();
    assert_eq!(err, "");
}

/// A dry run, an address that isn't one, a machine that can't be reached and another server keep nothing
#[test]
fn what_isnt_added_keeps_nothing() {
    let link = atm_there();
    let f = reaching(&link);
    assert_eq!(
        machine(&f, &["add", "box"], DRY).unwrap(),
        "[dry-run] would connect to box and add it once atm answers there\n"
    );
    assert_eq!(link.calls(), Vec::<Call>::new());
    assert_eq!(
        machine(&f, &["add", "box", "--port", "0"], TEXT)
            .unwrap_err()
            .to_string(),
        "--port 0 isn't a port"
    );
    assert!(machine(&f, &["add", "bad host!"], TEXT).is_err());
    assert!(machine(&f, &["add", "elsewhere"], TEXT).is_err());
    let other = Arc::new(FakeMachineLink::answering(|_| Ok(reply(404, ""))));
    let g = reaching(&other);
    assert!(machine(&g, &["add", "box"], TEXT).is_err());
    assert_eq!(kept(&f), Vec::<String>::new());
    assert_eq!(kept(&g), Vec::<String>::new());
}

/// A machine's workspaces and projects, those a workspace here lists marked
#[test]
fn a_machines_projects_are_read_through_its_connection() {
    let link = atm_there();
    let f = with_box(&link);
    assert_eq!(
        machine(&f, &["projects", "box"], TEXT).unwrap(),
        "Build box: default\n  atm  ATM  /src/atm\n  lab  Lab  /src/lab  (missing there)\nBuild box: Games\n  no projects\n"
    );
    workspace_cmd(&f, &["add-project", "--machine", "box", "atm"], TEXT).unwrap();
    workspace_cmd(
        &f,
        &[
            "add-project",
            "--machine",
            "box",
            "--all",
            "--server-workspace",
            "games",
        ],
        TEXT,
    )
    .unwrap();
    assert_eq!(
        machine(&f, &["projects", "box", "--workspace", "default"], TEXT).unwrap(),
        "Build box: default\n  atm  ATM  /src/atm  (listed)\n  lab  Lab  /src/lab  (missing there)\nBuild box: Games  (all listed in default)\n  no projects\n"
    );
    let listed = machine_json(&f, &["projects", "box"]);
    assert_eq!(listed["machine"], "box");
    assert_eq!(listed["workspaces"][0]["projects"][0]["listed"], true);
    assert_eq!(listed["workspaces"][1]["all_listed"], true);
    assert!(machine(&f, &["projects", "nope"], TEXT).is_err());
    assert!(machine(&f, &["projects", "box", "--workspace", "nope"], TEXT).is_err());
}

/// The list says where each machine is reached and which workspaces list which of its projects
#[test]
fn the_list_shows_each_machines_uses() {
    let f = with_box(&atm_there());
    workspace_cmd(&f, &["create", "work"], TEXT).unwrap();
    workspace_cmd(
        &f,
        &["add-project", "--machine", "box", "atm", "work"],
        TEXT,
    )
    .unwrap();
    workspace_cmd(&f, &["add-project", "--machine", "box", "--all"], TEXT).unwrap();
    workspace_cmd(
        &f,
        &[
            "add-project",
            "--machine",
            "box",
            "--all",
            "--server-workspace",
            "games",
            "work",
        ],
        TEXT,
    )
    .unwrap();
    assert_eq!(
        machine(&f, &["list"], TEXT).unwrap(),
        "box  Build box  ssh  me@box:2222  in default (all projects); work (ATM, all projects of games)\n"
    );
    let listed = machine_json(&f, &["list"]);
    assert_eq!(listed["machines"][0]["id"], "box");
    assert_eq!(listed["uses"][0]["workspace"], "default");
    assert_eq!(listed["uses"][1]["workspace"], "work");
    assert_eq!(listed["uses"][1]["entries"].as_array().unwrap().len(), 2);
}

#[test]
fn a_machine_is_renamed() {
    let f = with_box(&atm_there());
    assert_eq!(
        machine(&f, &["rename", "box", "Old box"], DRY).unwrap(),
        "[dry-run] would call the machine box Old box\n"
    );
    assert_eq!(
        machine(&f, &["rename", "box", "Old box"], TEXT).unwrap(),
        "The machine box is called Old box now.\n"
    );
    assert_eq!(machine_json(&f, &["rename", "box", "Box"])["name"], "Box");
    assert!(machine(&f, &["rename", "nope", "X"], TEXT).is_err());
    assert!(machine(&f, &["rename", "box", ""], TEXT).is_err());
}

/// Removing a machine removes its projects from every workspace, and says from which
#[test]
fn a_machine_is_removed_with_its_projects() {
    let f = with_box(&atm_there());
    assert_eq!(
        machine(&f, &["remove", "box"], DRY).unwrap(),
        "[dry-run] would remove the machine box, and its projects from every workspace\n"
    );
    assert_eq!(kept(&f), ["box"]);
    assert_eq!(
        machine(&f, &["remove", "box"], TEXT).unwrap(),
        "Removed Build box. Nothing on Build box changed.\n"
    );
    let f = with_box(&atm_there());
    workspace_cmd(&f, &["add-project", "--machine", "box", "--all"], TEXT).unwrap();
    assert_eq!(
        machine(&f, &["remove", "box"], TEXT).unwrap(),
        "Removed Build box, and its projects from default. Nothing on Build box changed.\n"
    );
    assert_eq!(kept(&f), Vec::<String>::new());
    let f = with_box(&atm_there());
    workspace_cmd(&f, &["add-project", "--machine", "box", "--all"], TEXT).unwrap();
    let removed = machine_json(&f, &["remove", "box"]);
    assert_eq!(removed["machine"]["id"], "box");
    assert_eq!(removed["workspaces"], json!(["default"]));
    assert!(machine(&f, &["remove", "box"], TEXT).is_err());
}

/// `add-project --machine`: one project, read through the connection, or all of a workspace's; then listed by
/// `atm workspace projects`
#[test]
fn a_machines_projects_are_added_to_a_workspace() {
    let link = atm_there();
    let f = with_box(&link);
    assert_eq!(
        workspace_cmd(&f, &["add-project", "--machine", "box", "atm"], DRY).unwrap(),
        "[dry-run] would add atm of default on Build box to the workspace default\n"
    );
    assert_eq!(
        workspace_cmd(&f, &["add-project", "--machine", "box", "atm"], TEXT).unwrap(),
        "Added to default: atm of default on Build box.\n"
    );
    assert_eq!(
        workspace_cmd(&f, &["add-project", "--machine", "box", "atm"], TEXT).unwrap(),
        "Already in default: atm of default on Build box.\n"
    );
    let calls = link.calls().len();
    let all: Value = serde_json::from_str(
        &workspace_cmd(
            &f,
            &[
                "add-project",
                "--machine",
                "box",
                "--all",
                "--server-workspace",
                "games",
            ],
            JSON,
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(
        all,
        json!({"workspace": "default", "machine": "box", "added": 1})
    );
    // All of a workspace's needs no connection
    assert_eq!(link.calls().len(), calls);
    assert_eq!(
        workspace_cmd(&f, &["projects"], TEXT).unwrap(),
        "atm  ATM  on Build box (box, its workspace default)\nall projects of games  on Build box (box, its workspace games)\n"
    );
    let listed: Value =
        serde_json::from_str(&workspace_cmd(&f, &["projects"], JSON).unwrap()).unwrap();
    assert_eq!(listed["projects"], json!([]));
    assert_eq!(listed["remote"][0]["machine"], "box");
    assert_eq!(listed["remote"][1]["all"], true);
}

/// ATM-1056: a machine named by its name, as `--name` gave it, and its project by the name `machine projects` prints
#[test]
fn a_machine_and_its_project_are_named_by_their_names_too() {
    let f = with_box(&atm_there());
    assert!(
        machine(&f, &["projects", "Build box"], TEXT)
            .unwrap()
            .starts_with("Build box: default\n")
    );
    assert_eq!(
        workspace_cmd(&f, &["add-project", "--machine", "build box", "ATM"], TEXT).unwrap(),
        "Added to default: ATM of default on Build box.\n"
    );
    let listed: Value =
        serde_json::from_str(&workspace_cmd(&f, &["projects"], JSON).unwrap()).unwrap();
    assert_eq!(listed["remote"][0]["id"], "atm");
    assert_eq!(
        machine(&f, &["rename", "Build box", "Old box"], TEXT).unwrap(),
        "The machine box is called Old box now.\n"
    );
    assert_eq!(
        machine(&f, &["remove", "Old box"], TEXT).unwrap(),
        "Removed Old box, and its projects from default. Nothing on Old box changed.\n"
    );
    assert_eq!(kept(&f), Vec::<String>::new());
}

/// ATM-1107: `remove-project --machine`, the reverse of `add-project --machine`: one project by its ID or name there,
/// or all of a workspace's, from what the workspace lists, with no connection; the machine and the other entries stay
#[test]
fn a_machines_project_is_removed_from_a_workspace() {
    let link = atm_there();
    let f = with_box(&link);
    workspace_cmd(&f, &["add-project", "--machine", "box", "atm"], TEXT).unwrap();
    let all_of_games = [
        "add-project",
        "--machine",
        "box",
        "--all",
        "--server-workspace",
        "games",
    ];
    workspace_cmd(&f, &all_of_games, TEXT).unwrap();
    let calls = link.calls().len();

    assert_eq!(
        workspace_cmd(&f, &["remove-project", "--machine", "box", "ATM"], DRY).unwrap(),
        "[dry-run] would remove atm of default on Build box from the workspace default\n"
    );
    assert_eq!(
        workspace_cmd(
            &f,
            &["remove-project", "--machine", "Build box", "ATM"],
            TEXT
        )
        .unwrap(),
        "Removed from default: atm of default on Build box. Nothing on Build box changed.\n"
    );
    assert_eq!(
        workspace_cmd(&f, &["projects"], TEXT).unwrap(),
        "all projects of games  on Build box (box, its workspace games)\n",
        "the other entry stays"
    );
    // All of games', the one such entry: its workspace there needn't be named
    let removed: Value = serde_json::from_str(
        &workspace_cmd(
            &f,
            &["remove-project", "--machine", "box", "--all", "default"],
            JSON,
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(
        removed,
        json!({"workspace": "default", "machine": "box", "server_workspace": "games", "project": null})
    );
    // Named, too
    workspace_cmd(&f, &all_of_games, TEXT).unwrap();
    assert_eq!(
        workspace_cmd(
            &f,
            &[
                "remove-project",
                "--machine",
                "box",
                "--all",
                "--server-workspace",
                "games"
            ],
            TEXT
        )
        .unwrap(),
        "Removed from default: all projects of games on Build box. Nothing on Build box changed.\n"
    );
    assert_eq!(link.calls().len(), calls, "no connection needed");
    let listed: Value =
        serde_json::from_str(&workspace_cmd(&f, &["projects"], JSON).unwrap()).unwrap();
    assert_eq!(listed["remote"], json!([]));
    assert_eq!(kept(&f), ["box"], "the machine stays");
    assert_eq!(f.runtime().unwrap().machines().uses().len(), 0);
}

#[test]
fn remove_project_machine_refuses_what_the_workspace_doesnt_list() {
    let f = with_box(&atm_there());
    workspace_cmd(&f, &["add-project", "--machine", "box", "atm"], TEXT).unwrap();
    let refused = |words: &[&str]| workspace_cmd(&f, words, TEXT).unwrap_err().to_string();
    let cases: [(&[&str], &str); 8] = [
        (
            &["remove-project", "--machine", "box"],
            "name the machine's project, or --all: `remove-project --machine M (PROJECT | --all) [WORKSPACE]`",
        ),
        (
            &[
                "remove-project",
                "--machine",
                "box",
                "--all",
                "default",
                "extra",
            ],
            "--all takes no project: `remove-project --machine M --all [WORKSPACE]`",
        ),
        (
            &["remove-project", "--machine", "box", "lab"],
            "default doesn't list lab on Build box (see `atm workspace projects default`)",
        ),
        (
            &[
                "remove-project",
                "--machine",
                "box",
                "atm",
                "--server-workspace",
                "games",
            ],
            "default doesn't list atm of games on Build box (see `atm workspace projects default`)",
        ),
        (
            &["remove-project", "--machine", "box", "--all"],
            "default doesn't list all of a workspace's projects on Build box (see `atm workspace projects default`)",
        ),
        (
            &[
                "remove-project",
                "--machine",
                "box",
                "--all",
                "--server-workspace",
                "games",
            ],
            "default doesn't list all projects of games on Build box",
        ),
        (&["remove-project", "--machine", "nope", "atm"], "nope"),
        (
            &["remove-project", "--machine", "box", "atm", "nowhere"],
            "no workspace nowhere",
        ),
    ];
    for (words, message) in cases {
        let error = refused(words);
        assert!(error.contains(message), "{words:?}: {error}");
    }
    let listed: Value =
        serde_json::from_str(&workspace_cmd(&f, &["projects"], JSON).unwrap()).unwrap();
    assert_eq!(
        listed["remote"][0]["id"], "atm",
        "nothing removed by a refusal"
    );
}

/// ATM-1056: a name two of the machine's projects have names neither: refused, saying their IDs
#[test]
fn add_project_machine_refuses_a_name_two_of_its_projects_have() {
    let twins = Arc::new(FakeMachineLink::answering(|call| {
        let Call::Http { path, .. } = call;
        Ok(match path.as_str() {
            "__atm/whoami" => reply(200, r#"{"atm": true, "version": "0.50.0"}"#),
            "api/v2/workspaces" => reply(200, r#"{"workspaces": [{"id": "default"}]}"#),
            "api/v2/workspaces/default/projects" => reply(
                200,
                r#"{"projects": [{"id": "t1", "name": "Twin", "path": "/src/t1"},
                                 {"id": "t2", "name": "Twin", "path": "/src/t2"}]}"#,
            ),
            _ => reply(404, ""),
        })
    }));
    let f = with_box(&twins);
    let refused = workspace_cmd(&f, &["add-project", "--machine", "box", "twin"], TEXT)
        .unwrap_err()
        .to_string();
    assert!(
        refused.contains("t1") && refused.contains("t2"),
        "{refused}"
    );
    assert_eq!(f.runtime().unwrap().machines().uses().len(), 0);
}

#[test]
fn add_project_machine_refuses_what_isnt_there() {
    let f = with_box(&atm_there());
    let refused = |words: &[&str]| workspace_cmd(&f, words, TEXT).unwrap_err().to_string();
    assert!(
        refused(&["add-project", "--machine", "box"])
            .starts_with("name the machine's project, or --all")
    );
    assert!(
        refused(&[
            "add-project",
            "--machine",
            "box",
            "--all",
            "default",
            "extra"
        ])
        .starts_with("--all takes no project")
    );
    assert_eq!(
        refused(&["add-project", "--machine", "box", "nope"]),
        "Build box's workspace default has no project nope (see `atm machine projects box`)"
    );
    assert_eq!(
        refused(&[
            "add-project",
            "--machine",
            "box",
            "atm",
            "--server-workspace",
            "elsewhere"
        ]),
        "Build box has no workspace elsewhere"
    );
    assert!(refused(&["add-project", "--machine", "nope", "--all"]).contains("nope"));
    assert!(
        refused(&["add-project", "--machine", "box", "--all", "nowhere"])
            .starts_with("no workspace nowhere")
    );
    assert_eq!(f.runtime().unwrap().machines().uses().len(), 0);
}
