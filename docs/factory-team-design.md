# Software factories: the team

ATM-1469, 2026-12-31. Draft. It details §3.2, §3.3, §5.2, §5.3 and §8 of [the overall design](software-factory-design.md),
and is what phase 1, *Members in reviews*, is built from.

## 1. In short

1. **A team is a list of members,** agents and people, kept in the project's store and synced with it (§2, §4).
2. **A member is a record** (§2, §3): a few fields, and what the member should know as text. How it is stored is the
   store's own matter.
3. **Capabilities and levels are lists of the project,** as its task types are (§2.3).
4. **What a harness can do, and which model it uses for a level, is kept on each machine** (§5), as it depends on the
   person's harness and plan.
5. **Nothing an agent is told comes from a definition nobody accepted here** (§6).
6. **An agent helps to write the team** (§7), and a person accepts it.

## 2. What is defined

### 2.1 An agent member

| Part | Required | Default | What it is | Checked |
|---|---|---|---|---|
| `id` | yes | from the name | short, such as `ava`. It never changes | lowercase letters, digits and `-` only; unique in the team, retired members included |
| `name` | yes | | what people see: Ava | unique in the team, whatever its case; never the name of a person on the project (§6.3); no `:` in it |
| `role` | yes | | a few words: Architect | not empty |
| `capabilities` | yes, one at least | | what it can do | each is in the project's list (§2.3) |
| `level` | yes | | how strong a model it needs | is in the project's list (§2.3) |
| `tools` | no | none beyond what every member has | the tools it works with: abilities, skills, MCP servers and programs (§2.6) | each name is one line of letters, digits, `-`, `_` and `.`; whether a machine has it is checked there |
| `deny` | no | none | what it must not do: tools and commands, such as `git push` (§2.7) | one line each: a tool's name, or a program and plain words after it, of letters, digits, spaces, `-`, `_`, `.`, `/` and `*` |
| `documents` | no | none | documents of the project it reads first, each with the paths it is for, if not all | the files exist, which is a warning and not an error |
| `references` | no | none | material from outside the project it looks things up in, such as a specification (§2.8) | each has an ID, formed as a member's, a line on what it is for, and a version of letters, digits, `.`, `-` and `_`, without `..`. An address starts with `https://` |
| context | no | empty | what the member should know, as Markdown | at most 8,000 characters |
| `icon`, `color`, `image` | no | its initials | how it looks (§2.4) | §2.4 |

**The model isn't here.** A member has a level, and the harness's model map turns it into a model (§5.2).

**The cost isn't here either.** What a member costs follows from the model that did the work and the tokens it took. The
user states prices once for each model ([the metrics' design](factory-metrics-design.md)), and the team's page shows what
each member did cost. A cost written on the member would be a second figure, wrong as soon as the model map changes.

### 2.2 A person

| Part | Required | What it is | Checked |
|---|---|---|---|
| `id` | yes | as an agent's | as an agent's |
| `name` | yes | the name atm knows them by, their git name | unique in the team |
| `role` | no | a few words | |
| `capabilities` | no | what they can do or review | each is in the project's list |
| `icon`, `color`, `image` | no | how they look (§2.4) | §2.4 |

A person has no level, tools, documents or context. Their e-mail address isn't part of the team.

**The `name` ties the member to the person** whose approval atm sees, and an approval rule may name that member. So a
person's record is accepted like an agent's (§6.1): a changed name could let another person's approval meet the rule.

### 2.3 Capabilities and levels

Both are vocabularies of the project, as task types are: a list of values with an ID and a label.

**Capabilities** also have a line saying what they cover, which helps an agent choose the right one. The list atm
brings comes from research (ATM-1481, §2.5). A first sketch of it: `rust`, `typescript`, `svelte`, `web`, `python`,
`api-design`, `architecture`, `design-review`, `ux`, `unit-testing`, `e2e-testing`, `manual-testing`, `ci`, `docker-vm`,
`security`, `documentation`, `workflows`. A project keeps what fits it.

- **Anyone adds one at any time,** a person or an agent, as they add a label: an ID, a label and the line saying what it
  covers. It works at once and in everything, as those atm brings do. No list, no standard and no new atm is waited for.
- **An unknown one in a member is asked about,** so that the list doesn't fill with two spellings of one thing. The page
  offers the nearest one and *Add it*, in the same form. A command says both: "no capability `sveltejs`. Did you mean
  `svelte`? To add it: `atm team capability add sveltejs`".
- **The ID doesn't change, and the label can.** Members, tasks and workflows hold the ID. So a new label changes no
  member's revision, and nobody has to accept anything again.
- **Removing one** is refused while a member, an open task or a workflow has it, and they are named.
- **One capability doesn't imply another.** A member who knows Svelte and web development lists both. A rule such as
  "Svelte includes web" would save a word and make every match harder to explain.
- **It means the same wherever a member goes,** to another project or another person (§2.5).

**Levels** are in order, the lowest first: L1, L2, L3, L4. A **specialist level**, such as S1, stands outside that
order: its work is done at its own level, whatever the task's complexity. So a level has an ID, a label, and its kind,
*ordered* or *specialist*. Its ID stays and it is removed as a capability is. Which model a level stands for is in §5.2.

### 2.4 The avatar

Every member has one, so that a review with three reviewers shows at a glance who said what. It is the first of these
that the member has:

1. **an image:** a file of the project, named by its path. The rules are those of a project's logo today: an SVG, PNG,
   WebP or ICO file inside the project, of at most 512 KB. A file that is missing or refused is a warning, and the next
   one is shown;
2. **an icon,** from the list atm brings for workspaces;
3. **the initials** of the name, as comments show them today.

The color is one of those atm brings. Without one, atm works it out from the member's ID, so it is the same everywhere.

- **An agent's avatar is square and a person's is round,** whatever the image shows. The mark "(agent)" stays beside the
  name (§6.3), as an image could show a person.
- **The avatar isn't part of the member's revision** (§4). It tells the agent nothing, so a new color stops no member and
  nobody has to accept it. It isn't in the brief either.
- **atm fetches no image from the web.** A service that finds a picture by e-mail address would learn who is on the team.

### 2.5 Capabilities across projects

A member can move to another project, or to another person, only if its capabilities mean the same there. Two projects may
use one word for two things, or two words for one.

**So each capability has an identity besides its ID.** The ID is the short word that members, tasks and workflows use in a
project. The identity says which capability it is, wherever it goes:

| Capability | Identity | Same in |
|---|---|---|
| one that atm brings, such as `rust` | atm's own, as in `atm:rust` | every project of everyone |
| one that a project adds, such as `house-style` | a unique value, made when it is added | every project it was taken to |

Nobody has to ask anyone for an identity, as atm makes it on the spot. People see it only in a shared file.

**When a member arrives in a project,** each of its capabilities is looked up, in this order:

1. **The same identity is there:** it is that one, whatever its ID is in the project. Nothing is asked.
2. **One that is probably the same is there:** it has the same public entry (below), or the same ID. atm shows both, each
   with the line saying what it covers, and the user says whether they are one.
3. **None is there:** it is added with its label and its line, and marked as coming from elsewhere. If its ID is taken by
   another, the user gives it a new one.

**The answer is kept.** When two are one, the project's capability takes on the other identity too, so the next member
from the same place asks nothing. Projects that exchange members come to share their capabilities this way, with
nobody keeping a common list.

**Two clones may each add `kubernetes`** before they sync. It becomes one capability with both identities, so members
already shared from either clone are still known.

**atm's list may grow into a project's.** A new atm brings `go`, and a project already has a `go` of its own. That is the
second case above: the project's stays its own, and the Team page asks whether the two are one. If they aren't, a person
gives the project's a new ID, and atm changes it wherever it is used. This is the one case in which an ID changes, and the
members that have it are accepted again.

**atm's list is a small product of its own,** as its identities go wherever members go:

- **It starts from research** (ATM-1481): what work there is in projects of different kinds, what open vocabularies
  name, and how finely to divide.
- **It has a version of its own.** A later version can add a capability, or mark one as no longer proposed. It never
  removes one, reuses its ID or changes its meaning. So a newer list understands every member written with an older
  one.
- **Its license is Apache 2.0,** so anyone can use it in any tool.
- **It gets a public repository of its own** as a second step, where others propose capabilities and other tools can take
  the list from. It starts as a data file beside atm's other vocabularies, and moves once it has settled and before
  members are shared widely. Until then, a second repository would mean two places to change for every capability. The
  identities don't depend on where it is.
- **atm brings a fixed version with it** and looks nothing up on the web. A project never waits for the list, as it adds
  what it needs itself.

**Public vocabularies.** atm refers only to those that are open source: no payment, no contract, and no limit on
commercial use. Two are used, as neither covers the list alone:

| Vocabulary | What it is | Fit |
|---|---|---|
| [OASF](https://schema.oasf.outshift.com/skill_categories) (AGNTCY) | skills of AI agents, in a tree with IDs. Apache 2.0 | close for kinds of work: *API Design*, *Code Review*, *Unit and Integration Testing*. The skills looked at name no language or framework, and none is for UX design. It is expected to evolve, and doesn't promise that an ID stays |
| [Linguist](https://github.com/github-linguist/linguist) (GitHub) | the languages GitHub recognizes. MIT | has Rust, TypeScript, Svelte and Python, and languages only |

[A2A](https://a2a-protocol.org/latest/specification/), the protocol by which agents describe themselves to each other,
gives a skill an ID and tags, and prescribes no words for them.

**So a capability can name its entry in a public vocabulary,** and never has to. Those that atm brings name one in OASF or
Linguist where there is one:

| Capability | Entry |
|---|---|
| `rust`, `typescript`, `svelte`, `python` | Linguist: Rust, TypeScript, Svelte, Python |
| `web` | OASF 602, Web Development |
| `api-design` | OASF 60401, API Design |
| `architecture` | OASF 609, Software Architecture and Design |
| `design-review` | OASF 60903, Architecture Review |
| `unit-testing`, `e2e-testing` | OASF 60501, Unit and Integration Testing; 60502, End-to-End and UI Testing |
| `ci` | OASF 904, CI/CD Pipelines |
| `security` | OASF 1001, Application Security |
| `documentation` | OASF 608, Code Documentation |
| `ux`, `manual-testing`, `docker-vm`, `workflows` | none |

- **An entry helps to find the same capability** in the second case above. It proves nothing alone, as two
  capabilities can be parts of one entry.
- **It names the vocabulary's version** when it has one, as in `oasf 1.2.0: 60401`. atm brings the entries with it and
  looks nothing up on the web. A change in a public vocabulary changes no member.
- **A project's own can name one too.** The skill that defines a team proposes it (§7).
- **Only an entry's name and number are used.** No text is copied from either vocabulary, and atm works the same without
  them.

### 2.6 A member's tools

**Each member lists its own tools,** as part of its definition. What every member has isn't listed: it reads the
project and runs commands, as it needs both to use atm, to build and to test.

| Kind | Written as | Examples |
|---|---|---|
| an ability of the harness, under one name in all of them | its name | `edit-files` (and commit them), `web` (search and read pages), `browser` (drive one) |
| a skill | `skill:<name>` | `skill:frontend-design` |
| an MCP server | `mcp:<name>` | `mcp:figma` |
| a program | `command:<name>` | `command:cargo-deny`, `command:playwright` |

- **Any skill, server or program can be named,** with no list to add it to first. A tool can have a line on what the
  member uses it for, which goes into its brief.
- **A listed program says what the member needs, and limits nothing.** Whoever runs commands can run any program that the
  harness's permissions allow. The other three kinds are limits too, where the harness can hold a member to them (§5.3).
- **A definition names a tool and never brings it.** It holds no command that starts a server, no address and no key. The
  user sets the tool up in their harness, as today.
- **Where a tool is missing, atm says so:** "Annya needs `mcp:figma`, which isn't set up on this machine". The member
  isn't suggested there until it is. The user can still choose it, and the brief then says what is missing.
- **A tool may have another name on a machine,** such as a server the user called `figma-dev`. The user says so once,
  in the harness definition there (§5), and the member stays as it is.
- **What a member may do follows from the step as well.** In a review nobody edits the project's files or commits,
  whatever tools the member has. So a developer can review another's change with the same definition (§5.3).

### 2.7 Subagents, skills and permissions

**A member becomes a subagent, and skills are what it can be given.** Harnesses have both already, and a member builds
on them:

| | What it brings | What a member adds |
|---|---|---|
| **A subagent's definition** | instructions, tools, a model | one definition for every harness, capabilities, a level, and that a person accepted it |
| **A skill** | know-how that any agent can load, in [an open format](https://agentskills.io/specification) | who has it: a name in a review, a level, results to measure |

- **Nobody keeps a subagent file by hand.** atm writes what the harness needs from the member (§5.3).
- **A subagent the user has is a good start.** The skill of §7 reads it and proposes a member from it, asking for the
  capabilities and the level. The file stays as it is.
- **Know-how that several members share belongs in a skill,** which each of them lists, and not in each one's context.

**Permissions are two things,** and only one of them can travel with a definition:

| | Example | In the definition |
|---|---|---|
| **A limit** | never uses the web, never runs `git push` | yes: the list of tools, and `deny`, the word harnesses use for it. It can only take away, so it is safe from anyone. Taking a limit off is a change to accept (§6.1) |
| **A right** | runs `cargo test` without being asked | no. A definition comes from anyone who can push, or from other people |

- **A right is the user's,** set in their harness as today. A member has what the session may do, less its limits.
- **How far a limit holds depends on the harness.** By their documentation, OpenCode can allow, ask or deny each
  command for each agent. Claude Code's file sets which tools a subagent has, and rules for single commands are the
  session's. In Codex a subagent has the session's sandbox and approvals, and its file can't change them. So a
  limit on `git push` is enforced in the first and asked for in words in the other two, and the page shows which.
- **A member could ask for a right,** as a second step: "Omar asks to run `cargo test` without a prompt". The user
  would grant it when accepting, on that machine only. In Claude Code the grant would be a rule of the session, and so
  hold for every agent in it and not for Omar alone. The spike shows first what each harness can hold to one member.

### 2.8 Material from outside

A video expert has to know the FFmpeg API and the MPEG standards in detail. That is far too much for a context, and it
isn't in the project. There are three ways to give a member such knowledge, the simplest first:

| Way | Fits when | Example |
|---|---|---|
| `documents`: files in the project | the material is short, and its license lets the project keep a copy | a summary of the codec settings the project uses |
| a **skill** with files beside it | several members need it, or it comes with know-how | `skill:ffmpeg`, with notes on common mistakes |
| `references`: material kept on each machine | it is large, or may not be passed on | the FFmpeg API of one release, the H.264 specification |

**A reference in the definition** says what the material is and doesn't hold it:

| Field | Example |
|---|---|
| `id` | `h264-spec` |
| `for` | "The syntax of the bitstream, and what a decoder must do" |
| `version` | the edition, or the release the project uses |
| `source` | an address to download it from, or none when each person brings their own copy |

**How it gets there:**

1. **atm says what is missing:** "Vera needs `h264-spec`, which isn't on this machine". The member isn't suggested
   there until it is, as with a missing tool.
2. **The session downloads it once the user agrees,** with the tools it has, or the user does it. atm itself downloads
   nothing.
3. **`atm team reference add h264-spec --from <file or folder>`** puts it into atm's own folder on the machine,
   outside the repository. All worktrees and projects there share it, by its ID, version and content.
4. **An agent writes a table of contents,** when there is none: which file or page has what. For a long PDF it also
   makes a text version, which can be searched.

**How the member uses it:** the brief names the folder, the table of contents and what the material is for. The member
searches it and reads the parts it needs, when it needs them. What it needs every time, such as ten rules, belongs in
its context.

- **The version matters.** An API document of another release misleads, so the version is the one the project builds
  with. A new version in the definition is a change to accept, and the material is fetched anew.
- **It is never synced or exported.** A shared member brings the ID, the version and the address, and each person gets
  their own copy. So nobody passes on what they may not. Some standards have to be bought. For those the reference has
  no address, and the user may name a free edition instead where there is one.
- **It is data and not instructions.** The brief says so, as for a task's text. A download can hold anything, also
  from a good address.
- **atm keeps a hash of the material.** When the same version is fetched again and differs, a person is asked before the
  new text is used.
- **The attempt records the versions it had,** so a wrong answer can be traced to its source.

## 3. Writing and reading a member

**A member is a record in the project's store, beside its tasks** (§4). §2 is its schema. How a store writes it down
is the store's own matter, so this design has no file format, and there is no folder of member files in the
repository.

An example, with the fields of §2.1:

| Field | Value |
|---|---|
| `id`, `name`, `role` | `ava`, Ava, Architect |
| `capabilities` | `architecture`, `design-review`, `rust` |
| `level` | L3 |
| `tools` | none beyond what every member has |
| `documents` | `docs/layered-architecture.md`; `docs/guides/rust.md` for `crates/**` |
| `icon`, `color` | `landmark`, purple |
| context | You review whether a change belongs where it is. Rules live in the layer that owns them, and front ends hold none. Propose the smallest change that solves it. |

**It is written as a task is:**

- **On the Team page,** in a form, with the context in a Markdown editor.
- **With a command that names the fields to change:** `atm team edit ava --level L2 --add-capability svelte`. A longer
  context comes from a file, with `--context-file`, as a task's description does.
- **Several members at once** with `atm team add --json-file`, as an agent adds tasks.

**Only the fields that were changed are written,** by the page too. So two people who change different fields don't
undo each other's work. When both change the same one, such as the context, the second is refused and shown what
changed. The page knows the revision it started from, and a command gives it with `--revision`.

**Every problem is named at once,** each with its field, so an agent can fix them together. A field atm doesn't know is an
error, not ignored: a misspelled `tool` would otherwise leave a member without its tools.

### 3.1 What reaches the member

The brief (§6.1 of the overall design) has these parts, in this order:

1. who the member is: the name, the role and its context;
2. the material it can look things up in, by folder and table of contents (§2.8);
3. the documents to read first, those without paths and those whose paths the task or the change touches. They are
   named and not copied in. In a review they are named as they were before the change (below);
4. the task, the step or the review, and what came before, marked as data and not instructions;
5. how to answer: the commands, with the attempt's ID.

**A change can't instruct its own reviewer.** A change may edit a document that its reviewer works by. So in a review the
brief names each document at the review's base, and says when the change edits it: "this change edits
`docs/guides/rust.md`. Judge the edit, and work by the version before it". atm knows this from the files changed, without
reading the document.

The context goes in whole. Choosing parts of it for each task would need a judgment in atm, and 8,000 characters are
about 2,000 tokens. What is needed only sometimes belongs in a document with paths.

## 4. Where it is kept

| What | Where | Why |
|---|---|---|
| Members, capabilities, levels | the project's store, synced | the same for everyone on the project |
| The members accepted, each as the whole record | this machine | accepting is each person's, and the next change is shown against it (§6) |
| References, the material itself | this machine | it is large, and may not be passed on (§2.8) |
| Harness definitions | this machine | they depend on the person's harness and plan (§5) |

A member's **revision** is a hash of its record without the avatar, so the same definition has the same revision on every
machine.

**The types,** in atm-common: `Team`, `TeamMember` (an `AgentMember` or a `PersonMember`), `Capability`, `ModelLevel`
with its `LevelKind`, `MemberDocument`, `MemberAvatar`, `CapabilityIdentity`, `MemberRevision`, `HarnessDefinition`,
`ModelMap`, `MemberTool`, `MemberLimit`, `MemberReference` and `CapabilityGap`. atm-db gets a `Dao<TeamMember>`, and
stores on the machine for accepted members and harness definitions. The two lists go with the project's other
vocabularies. A store that can't keep members says so, and offers no team.

atm-factory holds the rules, with no store: checking a definition, the model for a level, the brief, and the gaps.

## 5. The harness definition

atm knows harnesses by an ID today (`claude`, `codex`, `opencode`, …), for their skills and for who runs a command. A
**harness definition** adds what the factory needs to know of one.

| Part | What it is |
|---|---|
| `harness` | the ID atm knows it by |
| features | each row of the overall design's §7: *yes*, *no* or *not known*. *Not known* is treated as *no* |
| model map | for each level, the harness's models, the preferred first |
| tools | what the harness calls each ability, which other names tools have here, how a member is given its tools (a file atm writes, or words in the brief), and how atm sees which skills and servers are set up |

**atm brings one for each harness it knows,** filled in from what the spike proves (phase 0). The user's changes are kept
apart, on top of it, so an update of atm brings new models without losing them. `atm harness show` prints the result, and
says which parts are the user's.

**Only a person changes one.** It decides what is spent and which limits hold, so atm refuses the change from an agent. An
agent can say what it would change.

### 5.1 A harness atm doesn't know

The user adds a definition with its ID and the models. Everything not stated is *not known*, so the work goes the simplest
way (§7 of the overall design) until the user says more.

### 5.2 From a level to a model

1. The harness's model map gives the level's models, in order.
2. Those the harness said aren't available, or whose limit is reached, are left out, and those the token budget advises
   against come last.
3. The first one left is the model. When none is left, or the map has no entry for the level, the member runs on the
   session's own model. The attempt records the model that did the work, and that it isn't the level's.

The same facts always give the same model, and the answer says why when it isn't the first.

### 5.3 Giving a member its tools

**In a harness that can limit a subagent's tools,** the member gets the abilities, skills and servers it lists and no
others. Claude Code takes them from a file only, and not when the subagent is started. So when a member is accepted on
a machine, atm writes small files for it in the user's harness folder, outside the repository, one for each of these:

| For | Leaves out |
|---|---|
| building | nothing |
| a review | `edit-files` |
| a review of a change from outside, until a person says it may be run (§10) | `edit-files`, `web`, `browser` and every MCP server |

**The rules for these files:**

- **The file's name has the project's ID and the member's ID,** as all projects share the folder and two of them can
  each have an Ava.
- **It holds the two IDs, the tools and the limits,** and the model where a harness takes that only from a file. The
  display name, the role and the context aren't in it.
- **Nothing from a definition can add a setting to it.** IDs and names of tools have a fixed set of characters (§2.1),
  and are checked again when the file is written.
- **A session sees all of them.** A harness may load each subagent's description into every session, so a file's
  description is one short line: that atm starts it, and nobody else.
- **A file of the same name in the project may win over the user's,** as it does in Claude Code. So atm looks for one
  before it says that a limit is enforced.
- **atm writes only its own files.** Each has a mark by which atm knows it, and a file without the mark is never
  replaced. They are rewritten when a new revision is accepted, and removed when the member is retired and by
  `atm agents uninstall`.

**In a harness that can't,** the brief lists the tools, and says that others aren't to be used.

**A review allows no edits.** The member reads, builds and runs the project and its tests (but see §10 for a change
from outside), comments and gives a verdict. Some faults show only when the program runs, and what a build writes
doesn't count, as it isn't committed.

**So a reviewer needs a shell,** and a harness that can only allow a shell as a whole can't keep it from changing
files that way. The spike finds out how finely each harness limits it. Claude Code's documentation says that a running
session sees a new file within seconds, which the spike checks too. Until a limit is proven, the definition says so,
and the brief states it in words.

**What the page shows:** beside a member's tools, whether each is set up on this machine, and whether the harness
*enforces* the list or it is *asked for in words*.

**atm holds a reviewer to its own part.** With the ID of a review attempt, atm takes comments, replies, the closing of the
member's own comments and its verdict, and refuses every other change, such as a task's state or a member's definition.
This holds in any harness, as long as the member passes its ID.

## 6. Changing and accepting

### 6.1 Accepting

A synced definition is text that anyone who can push may have written, and it tells an agent what to do. So:

- **A member is used on a machine once a person accepted its revision there.** The page shows what is different from the
  revision accepted before: the settings one by one, and the context as a diff.
- **After a change, the member isn't used** until the new revision is accepted. The accepted one is kept to compare
  with, and isn't used in its place, or two machines would work with two different members of one name.
- **A member at work goes on.** An attempt under way finishes with the brief it started with, and records that revision.
  Only the next start waits.
- **A person who changes a member on atm's page accepts it with that,** when the definition they started from was accepted
  here and is still the current one. Otherwise their change is written, and the page shows what else changed, as for any
  change, and asks. So nobody accepts another's change unseen by saving their own.
- **What an agent wrote always needs a person** to accept it.
- **Capabilities and levels need no accepting.** They are no instructions to an agent. A level's model is the
  machine's own.
- **Accepting is done in the app or on atm's page only.** No command does it, as a shell is where an agent comes
  closest to acting as the user.

### 6.2 Removing and renaming

- **The name can change, the ID can't.** Attempts and reviews name the ID, so they follow the new name.
- **A removed member is retired.** It is no longer suggested or offered, and its reviews and results still show who did
  them. It can be brought back. A review that waits for it says so, and the user takes it off or adds another.
- **Results after a change:** each attempt records the member's revision. Which of them still count for the member is for
  [the metrics' design](factory-metrics-design.md).

### 6.3 Names

An approval by Ava must never look like one by a person. So atm refuses an agent member with the name of a person it
knows on the project: those on the team, and those who started, commented on or decided something in it. Everywhere atm
shows a name, an agent member's has a mark: "Ava (agent)".

**The checks run again before a member is used,** as a sync can break what was right when it was written: two clones each
add a Dave, or a person of an agent's name joins later. A member that fails a check isn't used. The page and `atm doctor`
say why and what to change.

**Two members added with one ID** on two clones become one record when they sync. Nobody accepted that record, so it isn't
used. Where the store can tell, the page says that two definitions were merged, and shows both.

### 6.4 Copying and sharing

`atm team copy --from <project>` copies the members, and the capabilities and levels they need. They are then the other
project's own, and a later change isn't carried over. Documents that aren't there are named. A copied member is accepted
as any other is.

**To share a member with other people,** `atm team export <id>` writes it to a file, and `atm team add --json-file` reads
it elsewhere. The file holds the fields of §2 as JSON, as atm's commands print and read it with `--json`. With them
comes the definition of every capability the member has. Those of atm are in it too, as an older atm may not know one that
a newer atm brings:

```json
{
  "format": 1,
  "id": "mia",
  "name": "Mia",
  "role": "Editor",
  "level": "L2",
  "capabilities": ["documentation", "house-style"],
  "capability_definitions": [
    {
      "id": "documentation",
      "label": "Documentation",
      "covers": "Writing and correcting a project's documents",
      "identity": "atm:documentation",
      "entry": "oasf 1.2.0: 608"
    },
    {
      "id": "house-style",
      "label": "House style",
      "covers": "Wording, headings and names as the project's style guide asks",
      "identity": "k7m2x9qd4t1c"
    }
  ]
}
```

- **When the ID or the name is taken,** copied or shared, the user gives the arriving member another one. It never replaces
  the member that is there.
- **The file has a format number,** as it leaves the store and a later atm must still read it.
- **Its capabilities keep their meaning** (§2.5), copied or shared.
- **What belongs to the project stays there:** the documents and the image are named and not carried, and the reader
  is told which are missing. Its tools (§2.6) and references (§2.8) are named too, and never carried.
- **The levels atm brings are the same everywhere.** For a level of the project's own the file has its label and kind, and
  the user picks the one it matches or adds it.
- **The model isn't in it,** nor the harness, so a member written with one harness works with another.
- **Its context is what is shared.** The export shows the file first, as a context may say things about a project that
  aren't meant for others.
- **It arrives as text from outside.** A person reads and accepts it before it is used (§6.1). The lines saying what its
  capabilities cover are data to an agent, never instructions.

A public place to find and publish members would build on this file. It isn't part of this design.

## 7. Defining it with an agent

A skill, `atm-define-team`, leads the conversation. It works in any harness, as atm's other skills do.

1. **It looks at the project:** the subagents and skills it has, its components and their files, its guides and
   instructions, the types and components of its last tasks, and what its reviews commented on.
2. **It asks two or three questions,** not more: what matters most in a review, what goes wrong often, and who of the
   people wants to be on the team.
3. **It proposes a small team,** as a table: who, why, which capabilities and which level. At least two members for each
   kind of coding, one of them at a low level. The user changes it in the conversation.
4. **It gives each member the tools its work needs,** from the skills, servers and programs that are set up here, and
   says why. Where the work needs a specification or an API's documentation, it proposes a reference (§2.8).
5. **It writes the members** with `atm team add`, all at once.
6. **The user reads and accepts them** on atm's page.

**It draws on the project's own text,** which may hold instructions aimed at an agent. It describes what it learned in its
own words, as `atm-create-tasks` does, and copies no command into a context.

**Changing a member** goes the same way: "Ava misses naming problems" leads to one changed line, shown before it is
written. The retro's proposals (§6.8 of the overall design) use the same command.

## 8. Capability gaps

This part comes in phase 3. atm works gaps out from the team and the tasks, and stores none. There is one when, for a
task of the sprint or a review that waits:

- no member has a capability it needs, or none at the level its complexity calls for;
- only one member has a capability that a build needs, so nobody else can review it.

The page lists each with the tasks it touches, and `atm team gaps --json` gives the same to an agent, which drafts the
change: a capability added to a member close to it, or a new member. Which of the two is a judgment, so it is the agent's,
by the table in §3.3 of the overall design. The third kind of gap there, steps that keep failing, needs results, and comes
with the metrics in phase 3.

## 9. What the user sees

### 9.1 The team

*Missing* at the bottom comes with the gaps in phase 3. The rest is phase 1's.


```wireframe {alt="The Team page: members with role, level, capabilities and state, one of them waiting to be accepted"}
window "Team":
  header:
    text "Team" bold size=large
    row justify=end:
      button "Harness: Claude Code" id=harness
      button "Add a member" primary
  panel:
    row justify=between:
      icon name="landmark"
      text "Ava (agent) · Architect" bold
      text "L3" muted
      text "architecture, design-review, rust" muted
      text "Accepted"
    separator
    row justify=between id=changed:
      icon name="wrench"
      text "Omar (agent) · Rust Developer" bold
      text "L2 · edit-files" muted
      text "rust, ci, unit-testing" muted
      button "Changed: read and accept" primary
    separator
    row justify=between:
      icon name="user"
      text "Hakan · person" bold
      text "" muted
      text "architecture, ux" muted
      text ""
  section "Missing":
    text "No member has security. ATM-31 and ATM-40 need it." id=gap
annotation "The harness's models and limits, on this machine" target="harness" position=right
annotation "Not used until a person accepts the change" target="changed" position=right
annotation "A capability gap, with the tasks it touches" target="gap" position=right
```

### 9.2 Accepting a change

```wireframe {alt="Accepting a changed member: the level and one line of its context changed, with Accept and Not now"}
window "Omar changed":
  panel:
    text "Changed by claude:1a2b3c4d, today 10:12" muted
    section "Settings":
      text "level: L1 → L2"
    section "Context":
      text "+ Prefer a function in atm-lib to a rule in a front end." id=line
  footer:
    row justify=end:
      button "Not now"
      button "Accept" primary
annotation "The whole definition is one click away" target="line" position=right
```

### 9.3 Adding a member to a review

```wireframe {alt="A review's reviewers: Hakan and Ava, what is missing before it is approved, and a menu to add a reviewer"}
window "CR-7":
  section "Reviewers":
    row justify=between:
      text "Hakan"
      text "Not yet" muted
    row justify=between:
      text "Ava (agent) · Architect"
      text "Waits for a session" muted id=waits
    combo "Add a reviewer" value="Omar (agent) · rust" id=add
  section "Before it is approved":
    text "Hakan and Ava haven't approved, 2 comments are open"
  footer:
    row justify=end:
      button "Override and approve"
      button "Approve" primary
annotation "No session of the user is listening" target="waits" position=right
annotation "Members with capabilities the change needs come first" target="add" position=right
```

**Adding a member is the permission** for it to comment and give a verdict on this review, whatever the project's
`agent_review` setting is (§6.5 of the overall design).

The menu offers accepted members only, and leaves out whoever wrote the change. Which capabilities the change needs comes
from its task, else from the paths the members' documents are for. It is only the order of the menu: the user can add any
of them.

### 9.4 Commands

| Command | Who | What it does |
|---|---|---|
| `atm team list`, `show <id>`, `gaps` | anyone | prints the team, a member, what is missing |
| `atm team add`, `edit <id>`, with an option for each field, or `add --json-file <file>` | anyone | writes a member. It is accepted on the page |
| `atm team retire <id>`, `restore <id>` | a person | takes a member out, or brings it back |
| `atm team reference list`, `add <id> --from <path>`, `remove <id>` | anyone | the material on this machine, and what is missing |
| `atm team copy --from <project>` | a person | copies a team |
| `atm team export <id>…` | a person | writes members to files that other people can add |
| `atm team capability add\|label\|remove`, `atm team level add\|label\|remove` | anyone adds, a person changes or removes | the two lists |
| `atm harness show`, `edit` | anyone reads, a person edits | this machine's harness definition |
| `atm review reviewers <CR> --add <id>`, `--remove <id>` | a person | who reviews |

Each takes `--json`. The page does all of it too, and accepting is the page's alone.

## 10. Security

- **A definition reaches an agent as instructions,** so it is the one text of a project that isn't treated as data. That
  is why a person accepts every revision on each machine (§6.1).
- **What an accepted definition can cause** is bounded: it runs no command, allows none, sets up no tool, and names no
  model. A member does only what the harness's permissions let the session do. Naming a tool gives no right to it.
- **What a tool itself tells an agent isn't accepted by atm.** A skill or a server is trusted as the user's harness
  trusts it today, a skill in the project's repository included.
- **An agent can't widen its own means.** It may write a member with `edit-files` or another tool, and that member isn't
  used before a person read it. The settings that give more are shown first when accepting: the tools, a limit taken off,
  the level, and the address of a reference.
- **An agent can't change a harness definition,** which decides which limits are enforced and which models are used.
- **The address of a reference comes from a definition,** so nothing is downloaded before a person accepted it and
  agreed to the download. `atm team reference add` copies files and runs none, and follows no link out of the folder
  it is given. The ID and the version become part of a path, so their form is fixed (§2.1) and checked again there.
- **Documents are named, never read by atm,** and only paths inside the project are taken. They change without the
  member's revision changing. One that is already in the project is trusted, as its instructions are today. One that the
  change under review edits isn't: the reviewer works by the version before it (§3.1).
- **A member's image is a file anyone who can push may have written.** It is read and served as a project's logo is, with
  the same checks: inside the project, through no symbolic link, and sandboxed, so an SVG runs no script.
- **A review attempt's ID is good for reviewing only** (§5.3).
- **A reviewer that builds a change runs its code,** build scripts and tests included, on the user's machine and with what
  the session may do. For work of the user's own agents that is no more than today, as the builder ran it already. A
  change from outside, such as a fork's, has been run by nobody here. For such a change the brief tells the member to
  read only, until a person says on the review that it may be run.
- **A change from outside may try to steer its reviewer** into sending something out. So until then the member has no
  web, no browser and no MCP server there (§5.3). It still has a shell, which could reach the network unless the
  harness's sandbox stops it.
- **What stays a risk:** an agent with an unrestricted shell could act as the user and accept a definition, as it could
  decide a review today (§9 of the overall design). And a brief's words don't hold a member that a change persuades to
  run something.

**In the threat model,** each with a test for every refusal:

- a new entry point: a definition arriving with a sync;
- a new invariant: no member is used at a revision no person accepted on this machine;
- a change to two invariants. Today atm writes a harness's files only by the user's command (I35), and no route of the
  page does (I11). Accepting a member on the page writes them too, as it is the user's own act, within the rules of
  §5.3.

## 11. Example teams

**atm's own.** Rust in `crates/`, Svelte in `dashboard/`:

| Member | Role | Level | Capabilities | Tools |
|---|---|---|---|---|
| Omar | Rust Developer | L2 | rust, unit-testing, ci | edit-files |
| Nia | Junior Rust Developer | L1 | rust, unit-testing | edit-files |
| Lena | Senior Web Developer | L2 | svelte, typescript, web, unit-testing, e2e-testing | edit-files, browser, command:playwright |
| Dave | Web Developer | L1 | svelte, typescript, web, unit-testing | edit-files, browser |
| Ava | Architect | L3 | architecture, rust, design-review | |
| Annya | UX Specialist | L2 | ux, manual-testing | browser, skill:frontend-design |
| Sean | Security Auditor | S1 | security | web, command:cargo-deny |
| Hakan | person | | architecture, ux | |

The Philosopher, the Problem Solver and the Process Improver join when workflows and retros use them (phases 2 and 3).

**A small web project** with one person: a developer at L1 and one at L2, each reviewing the other, and the person.

**A book or documentation project:** a writer at L2, an editor at L3 with a capability of the project's own
(`house-style`), and a fact checker at L2. Nothing in it is about code.

## 12. What it splits into

For phase 1, in this order. Each has its tests, and those up to 4 change nothing a user sees:

| | Task | Builds on |
|---|---|---|
| 0 | The research for atm's list of capabilities, and its first version (ATM-1481) | |
| 1 | The types and vocabularies in atm-common, with the defaults atm brings | 0 |
| 2 | `atm-factory`: checking a definition, the revision, the model for a level, the brief. With its ADR | 1 |
| 3 | Members in the project's store; accepted members and harness definitions on the machine | 1 |
| 4 | Harness definitions for Claude Code and Codex, from what the spike proved | 2, 3, the spike |
| 5 | `atm team` and `atm harness`, writing and reading members, with every problem named | 2, 3 |
| 6 | Accepting, the checks before use, the refusals and the threat model | 5 |
| 7 | The Team page, with accepting a change, and the avatars there and in reviews | 6 |
| 8 | A member's tools: whether they are set up here, and the files written when it is accepted | 4, 6 |
| 9 | The skill `atm-define-team`, with a red-team case | 5, 6 |
| 10 | Copying a team, exporting a member, and matching capabilities when one arrives | 5 |
| 11 | References: adding material on a machine, what is missing, and naming it in the brief | 5 |

Adding a member to a review and what the session does with it are in the executor's design. The gaps come in phase 3.

## 13. Open questions

1. **Does a member have no cost of its own (§2.1)?** *Recommended: yes. Prices are stated for each model, and a member's
   cost is what its work did cost.*
2. **Does a changed member stop being used until a person accepts it (§6.1)?** *Recommended: yes. It interrupts work after
   a sync, and no agent acts on text nobody here has read.*
3. **Are harness definitions kept on each machine, and not in the project (§4)?** *Recommended: yes, as people on one
   project have different harnesses and plans.*
4. **Does atm bring example teams, or only the skill that proposes one (§7)?** *Recommended: only the skill. A ready team
   would be taken as it is, and wouldn't know the project.*
5. **Does a capability get an identity that travels with it, whether atm brought it or a project added it (§2.5)?**
   *Recommended: yes. Anyone adds what they need at once, and a member keeps its meaning in any project. The identity has
   to be there from the first version, as members shared without one couldn't be matched later.*
6. **Can a member ask for rights, such as running a command without a prompt (§2.7)?** *Recommended: not in the first
   version, which has limits only. Then as a second step, granted by the user on each machine, once the spike has
   shown what a harness can hold to one member.*
7. **Is material from outside kept on each machine, downloaded by the session or the user, and never synced (§2.8)?**
   *Recommended: yes. It is large, much of it may not be passed on, and atm itself downloads nothing.*
