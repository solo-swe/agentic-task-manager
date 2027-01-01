# The list of capabilities

ATM-1481, 2027-01-01. Draft. It details §2.3 and §2.5 of [the team's design](factory-team-design.md): which capabilities
atm brings, how they were chosen, and how the list changes. The list is a data file,
[capabilities.json](../crates/atm-common/schema/capabilities.json), version 1.0.0.

## 1. In short

1. **58 capabilities in nine groups,** each with an ID, a label and a line saying what it covers (§2).
2. **One gets in when it changes who should do or review a task** (§3). A kind of task, a role, a level and a tool
   don't. An act, such as reviewing, does only when it takes an ability that those who know the subject don't have.
3. **Two open vocabularies were read whole,** OASF and Linguist. 50 capabilities name an entry in one of them (§4).
4. **Tried on 67 finished tasks of this project** by two agents that didn't see each other's choices. They chose the
   same on 49. Where they didn't, one of them mostly named one capability more (§5).
5. **An ID is for good** once a release of atm has brought it. It is never removed, reused or given another meaning (§6).

## 2. The list

| Group | Capabilities |
|---|---|
| Languages | `c`, `cpp`, `csharp`, `dart`, `elixir`, `go`, `java`, `kotlin`, `objective-c`, `php`, `powershell`, `python`, `ruby`, `rust`, `scala`, `shell`, `swift`, `typescript` |
| Frameworks | `angular`, `react`, `svelte`, `vue` |
| Building software | `web`, `backend`, `desktop-apps`, `mobile-apps`, `databases`, `version-control`, `performance`, `security` |
| Design | `architecture`, `api-design`, `ux`, `accessibility` |
| Testing | `unit-testing`, `e2e-testing`, `manual-testing` |
| Delivery and operations | `ci`, `release-management`, `containers`, `kubernetes`, `virtual-machines`, `cloud`, `infrastructure-as-code`, `observability` |
| AI and data | `agent-instructions`, `ai-applications`, `machine-learning`, `data-engineering`, `data-analysis` |
| Words | `documentation`, `writing`, `editing`, `fact-checking`, `translation` |
| Product and process | `product-management`, `research`, `workflows` |

- **A group is only for finding one** on a page that proposes 58. It decides nothing, and a project's own capability
  needs none.
- **A project doesn't start with 58.** It has those its members, tasks and workflows use, and gets another one from the
  list, or of its own, when it is first needed.

### 2.1 What a task is given

**A capability is named when the task would go wrong in the hands of somebody without it.** That is usually one to
three. Three rules settle most cases:

- **A framework includes its language.** A Svelte component, with the TypeScript in and beside it, is `svelte`. Code
  outside of the components is `typescript`. This isn't one capability implying another (§2.3 of the team's design):
  the lines say which work belongs to which.
- **The tests that come with a change belong to its language.** A testing capability is for work that is about tests.
- **Design is deciding and judging.** Building to a finished design takes the language, and not `architecture`,
  `api-design` or `ux`.

## 3. What gets in

| Test | In, for example | Out, for example |
|---|---|---|
| **It changes who should do or review a task** | `desktop-apps`: what differs between Windows and macOS isn't known to everybody who writes Rust | *dependency updates*: whoever knows the language can do them |
| **It is a subject, or an act that takes an ability of its own,** which those who know the subject don't have | `architecture`, a subject; `fact-checking`, as being able to write doesn't include it | *code review*, *design review*: they take knowing the language or the architecture, and nothing else |
| **It isn't told by something else atm has** | `security` | *senior* (a level), *tester* (a role), *bugfix* (a task type), *Playwright* (a tool) |
| **It can be told from its neighbors in a line** | `containers` and `virtual-machines` | *visual design* beside `ux`: no line kept them apart |
| **It is wider than one product,** unless that product is a field of its own | `kubernetes` | *Terraform* and *Ansible*: both are `infrastructure-as-code` |

**Five acts are in by the second test:** `manual-testing`, `editing`, `fact-checking`, `translation` and `research`.
Somebody can know a subject well and do none of them well. A review is asked for by the step, and the capability says
of what.

**How finely to divide** follows from the first test. Languages are separate, as few know many of them. TypeScript and
JavaScript are one, as whoever reviews one can review the other. C and C++ are two, as that doesn't hold for them.

### 3.1 Which languages

Those that Linguist lists as popular and as programming languages, but for four: CoffeeScript, DM, Groovy and Perl.
HTML and CSS from that list are in `web`. Which frameworks are in, and the four languages left out, is a judgment and
not a count. It costs little when wrong, as a project adds what it misses at once.

### 3.2 Left out

- **OASF's skills of a model,** such as *Text Completion* or *Chain-of-Thought Structuring*. They say what a model can do,
  and the level stands for that.
- **Fields far from building software or writing,** such as finance, law, medicine, marketing and sales. No project at
  hand could show whether the lines are right. A project adds its own.
- **Knowing the differences between operating systems** outside of apps, such as paths on Windows. One task of 67 asked
  for it.

## 4. The sources

| Source | Version | License | Read | Used for |
|---|---|---|---|---|
| [OASF](https://schema.oasf.outshift.com) | 1.2.0 | Apache 2.0 | all 496 skills | entries of 30 capabilities |
| [Linguist](https://github.com/github-linguist/linguist) | 9.8.2 | MIT | all 869 languages, and its list of popular ones | entries of 21 capabilities |
| The finished tasks of this project | | | the labels of all 1,387, and 67 tasks in full | what work there is, and the trial |

- **Both vocabularies can be used in any product** without payment or contract. Only names and numbers are taken from
  them, and every line in the list is atm's own.
- **Eight capabilities have no entry:** `angular`, `react`, `desktop-apps`, `performance`, `ux`, `manual-testing`,
  `virtual-machines` and `workflows`.
- **Three kinds of work were missing from the first idea of the list** and are common in the tasks here: storage (116
  tasks have the label), desktop apps (88) and performance (44). Instructions for agents and releases came from the
  tasks read in full.
- **Only this project's tasks were read.** What a web shop, a book or a data project needs comes from the vocabularies
  and the example teams in §11 of the team's design, and from no real tasks.

## 5. The trial

Two samples of finished tasks were drawn at even distances over all of them. Two agents gave each task its capabilities:
the one that wrote the list, and a second that had only the list and the start of each task's text, and saw no choices of
the first. The list was improved after each sample.

| | First sample | Second sample |
|---|---|---|
| Tasks | 40 | 27, none from the first |
| Both chose the same | 31 | 18 |
| One named one capability more | 8 | 9 |
| Each named one that the other didn't | 1 | 0 |
| Same choice, and the second agent named no doubt | 16 | 5 |

**In no task did the two name different subjects for the same work,** but for one (ATM-1283), where one saw
*performance* and the other *databases* in reading less from a store. In four tasks they differed on a language or a
framework: three in Svelte, where one also named `typescript`, and ATM-702, a badge that wraps, where only one named
`svelte` beside `web`.

**21 tasks were clear to both:** ATM-18, 219, 264, 509, 557, 579, 654, 719, 759, 883, 897, 976, 1022, 1049, 1058, 1095,
1134, 1210, 1320, 1355 and 1462.

**Where there was a doubt,** and what came of it:

| Doubt | Tasks | Settled by |
|---|---|---|
| Does a framework include its language? | 88, 160, 298, 333, 831, 1172, 1390, 1424 | yes, said in each framework's line |
| `web` beside a framework? | 267, 702 | both, when layout or the browser is the hard part |
| Does building to a finished design need `ux`, `api-design` or `architecture`? | 121, 123, 314, 362, 368, 402, 606, 650, 685, 755, 795, 805, 1357, 1456 | no: these are for deciding and judging |
| Where does `databases` end? | 72, 171, 1155, 1206, 1245, 1257, 1283, 1405 | files and locks are in, code that only uses a store is out |
| A fixed version of a vulnerable package: `security`? | 937, 1309 | no: its language |
| Nothing for git, and nothing for trying out a technology | 123, 1206, 1405 | `version-control` and `research` are new |
| Is software about work steps `workflows`? | 229, 314, 438, 1155 | no: that is for a team's own work |
| Is a second subject big enough to name? | 24, 53, 194, 410, 459, 473, 544, 615, 994, 1101 | left to whoever gives the task its profile |

- **The last row stays,** as no line can say how much is enough. It costs little: naming one more asks for one more
  reviewer or a more able member, and the user settles a task's profile anyway.
- **The second sample wasn't better than the first,** although the lines had been improved. Its doubts were mostly new
  ones. The last improvements weren't tried again.
- **The example teams** in §11 of the team's design can be written with the list: atm's own, the small web project,
  and the book project with `writing`, `editing` and `fact-checking`. `house-style` stays the project's own.

## 6. How the list changes

**These rules hold from the first release of atm that brings the list.** Until then anything in it may change, and it
stays at 1.0.0, so that a mistake found while the types are built doesn't stay in everybody's list.

| Change | Allowed | Version |
|---|---|---|
| A new capability | yes | 1.1.0, the middle number |
| A new label, a clearer line, another entry | yes, when the meaning stays | 1.0.1, the last number |
| No longer proposing one | yes: it gets `retired` with the version, and `instead` with the IDs to use | the middle number |
| Removing one, using its ID again, giving it another meaning | never | |

- **A capability that turns out to be two** is retired, and two new ones take its place. Members that have it keep it, and
  the page proposes the new ones.
- **The first number never changes,** as nothing may break. It is there so that the version reads like any other.
- **The identity** is the prefix `atm:` and the ID, as in `atm:rust`. So it isn't written for each one in the file.
- **A release of atm takes in the list as it is in the file** and looks nothing up. The changelog names what is new.
  What a new version does to a project that has a capability of the same name is in §2.5 of the team's design.
- **A test holds the rules:** every ID of a released version is still there, IDs are well formed and there once, and
  each has a label, a line and a group. It comes with the types (task 1 of §12 there).

## 7. A public repository

**When:** once the types are built and two or three real teams have been written with the list, and before members are
shared widely. Until then it is a file beside atm's other vocabularies.

| Part | Proposal |
|---|---|
| Name | `solo-swe/agent-capabilities`, as the list isn't about atm alone |
| Files | `capabilities.json`, `README.md` with §2 and §3 of this report, `CHANGELOG.md`, `LICENSE` (Apache 2.0) |
| Checks | the test of §6, on every push and pull request; each entry is looked up in its vocabulary |
| Releases | a tag for each version. atm takes one in as a copy, in a commit that names the version |
| Suggesting one | an issue with four questions: the ID, its line, two tasks that only somebody with it should do, and the nearest capability with what tells them apart |
| Deciding | the owners of the repository, by the tests of §3 |

The prefix stays `atm:` there, as members already carry it. The repository is created only once the user has agreed to it.

## 8. Open questions

1. **Is a long list right, with 58 and not about 20?** *Recommended: yes. Only the ones in use are in a project, and a
   capability from the list means the same everywhere, which one that each project adds doesn't.*
2. **May reviewing code or a design be no capability of its own (§3)?** *Recommended: yes. Whoever knows the
   architecture can review one, and the step says that it is a review.*
3. **Is the public repository as proposed (§7), once its time has come?** *Recommended: yes.*
