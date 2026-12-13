# Shared: several people on one shared branch, each with their agents

A project whose workflow says `"shared": true` (`atm project workflow --json`; set with `atm project workflow set
<type> --shared true`) has a few people, each with their own agents, working on **one branch** for the sprint
(ADR-014). Every clone has `tasks.json`, and a start or a done lives only in yours until you push it. So, on a shared
branch, around each task:

1. **Before taking a task, pull:** `git pull --no-rebase` (the branch's own upstream; never another remote).
   `tasks.json` merges task by task through atm's merge driver (`atm db init` registers it). Resolve any other conflict
   as you would your own, and stop if you can't.
2. **Take the task** (`atm loop next --claim`, or `atm task state <id> in_progress`), then **push the start at once:**
   `git commit -m 'chore: start <id>' -- .agentic-task-manager/tasks.json`, then `git push`. If the push is
   rejected, pull and push again. If the merge gave the task to someone else (their start was newer), atm drops your
   claim and says so the next time it reads the claims; your commands on the task are refused (exit code 4, "in
   progress by …"). Leave it to them: take the next task.
3. **Do the task** as usual: commit its work with `atm vcs commit`.
4. **After done** (or in review, or blocked), **push its status with the work:** `atm task state <id> done` writes
   `tasks.json` after your commit, so commit it once more, `git commit -m 'chore: <id> done' --
   .agentic-task-manager/tasks.json`, then pull and push, so the others' tasks waiting on it become ready.

What else changes:

- **Who did it:** a start and a done record the person, their version-control user's name and email
  (`started_by_person`, `completed_by_person`), beside your agent session. `atm task details` shows the name.
- **Questions on the user** (`blocked --on user`) are for any of the people: whoever answers first answers.
- **Reviews of a range** include the others' commits on a shared branch: open one only over a range your task's
  commits alone make, or review a document with `--file`. `batch` and `none` work as usual.
- **Archive** only when the user asks: one person archives, at the end of the sprint.
- **Shared files** (the changelog, what's new, the version) are written once, in the release task.
- Never force-push, rebase pushed commits, or push to a remote or branch the workflow doesn't name.
