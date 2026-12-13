## crates/atm-vcs/src/fake.rs:41-63 · round 1 · t1
> /// A commit: its files, its message and the commit before it.
> #[derive(Debug, Clone, Default, PartialEq, Eq)]
> pub struct FakeCommit {
>     pub files: Files,
>     pub message: String,
>     pub parent: Option<String>,
> }
>
> /// A commit made through a handle: its ID, the files named and its message.
> #[derive(Debug, Clone, PartialEq, Eq)]
> pub struct MadeCommit {
>     pub sha: String,
>     pub files: Vec<String>,
>     pub message: String,
> }
>
> /// What every handle of one repository shares: the trees made from a patch, the commits made.
> #[derive(Debug, Default)]
> struct Made {
>     trees: HashMap<String, Files>,
>     commits: Vec<MadeCommit>,
> }

- [x] **Hakan Serce** · 2026-12-10T16:39:56Z · c1
  Why do we need all of these, why can't we not use mockall to mock Vcs trait? How does that compare to this?

  Then, if we are going to keep these, what is this naming scheme again, MadeX, Made? We need to fix all.
  - **claude:04883633** · 2026-12-10T16:43:33Z · c2
    Why not mockall: we have both, for different things. `MockVersionControl` (mockall) answers each call as a test scripts it and checks which calls were made: right where a unit makes one or two calls whose answers don’t depend on each other (we keep it for those). The code under `FakeRepository` (review rounds, the code module, documents) makes dozens of calls whose answers must agree with each other: a diff worked out from two trees, a patch applied to a tree and that tree read back, a commit made and then found in `HEAD`’s history. With mockall each test would script every one of those answers by hand (and keep them consistent), and would check the calls made rather than what comes out, so a refactor that calls git differently breaks tests that are still right. One fake that answers from what it holds, as git would, replaced three hand-written copies (ATM-921). Its fields are the repository’s data; its two shared parts are what its handles wrote.

    Names fixed in 4e54042: `RepositoryCommit` (a commit the repository holds), `CommitLogEntry` and `HandleLog` (what its handles wrote: commits and patched trees; `commit_log()`), `WorkingCopyFile`. Across the workspace too: `MadeOn` → `CommentOrigin`, atm-db’s `Updated` → `WorkspaceChangeReport`, `AskedElsewhere` → `QuestionsElsewhere`, `Reading` → `PartialChain`; the tests’ `Named`/`Read` aliases named for what they are and the `Shared` alias gone. Outcome variants (`Registration::Updated`) and a participle before a noun (`ChangedFile`, like the guide’s `VisitedSet`) are left as the naming rule allows.
