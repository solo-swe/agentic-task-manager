# Record clocks, one merge rule, and clones following a store switch

ADR-022's design. The tasks: ATM-1436 (clocks and `resolve`), ATM-1437 (convert), ATM-1438 (the stores keep the
rule), ATM-1439 (following a switch), ATM-1440 (what a store needs). The scenarios they must pass:
`crates/atm-cli/tests/cli/store_switch.rs` (ATM-1434), five of seven failing when written.

## 1. The clock

A **hybrid logical clock** (`Hlc`, atm-common's `hlc`): `wall` (milliseconds since 1970, from the runtime's clock,
which counts whole seconds today), `count` (a counter for changes in the same millisecond), `replica` (the ID of the
atm that made the change). Ordered by `wall`, then `count`, then `replica`: a total order, the same in every clone.

- **The replica** (`ReplicaId`): a UUID v7 each running atm makes once (the runtime's `replica()`, a fixed one in the
  tests' memory runtime). It only tells two changes of the same moment apart, so it needs keeping nowhere; two atms
  never share one.
- **Ticking**: a change's clock is later than every clock of the record it changes: the wall time when that is later,
  else the record's latest clock with `count` + 1. So a field changed after its value was seen always wins over that
  value, even when a clone's wall clock is behind or steps back; no clone keeps a "last clock" of its own.
- **Written as text** (`1798617977000.3@01a2c5b0…`), parsed strictly; one that can't be read counts as missing (§3.3).

## 2. The record

Each record (a task, an inbox item, a review, a comment) carries beside its fields:
- `clocks`: field name → `Hlc`, for each field written since clocks came;
- `deleted`: absent, or the `Hlc` it was deleted at (a deletion is a field like any other);

as part of atm-common's Rust types, with specta, so every front end and store sees them.

A field's value and its clock always travel together. How a store keeps them is its own: the files keep `clocks` as an
object on the record; sidedb keeps each field's clock as a field of its own, written in the same change as its value,
so Loro's order picks a value and its clock together (ATM-1438; until then, sidedb's ninth schema version keeps
`clocks` as one field, and `deleted`).

Tasks carry them first (ATM-1436); inbox items, reviews and comments follow as `ClockedRecord`s of their own.

## 3. The merge rule

`resolve(a, b) → record` (atm-common's `merge_rule`, pure, beside the records, so the stores' merge driver and settling
below atm-lib use it too), over any `ClockedRecord`:

1. For every field either side has, the value with the higher clock; the other's value is dropped.
2. `deleted`: the higher clock of the two, if any. A record is deleted when its `deleted` clock is higher than the
   clock of every field. A later change of any field undeletes it; an earlier one doesn't.
3. **A field without a clock** (written before clocks) takes its record's `updated_at` as its clock, with `replica`
   left empty, so any clocked change of the same instant is later. Equal clocks on both sides, possible only there,
   are settled by the values' canonical JSON, the greater winning: two clones resolving the same two old records get
   the same result.
4. A field one side has and the other doesn't is kept: absence isn't a change.
5. **A list only ever added to** (a task's notes, commits, related tasks, blocks, review rounds, attempts and sprint
   history; `ClockedRecord::ADD_ONLY`) holds the union of both, with the later clock (ADR-022's amendment, ATM-1438).
   Notes by when they were written; commits and related tasks once each, in one order; intervals one per start, an
   ended one over one still open.

The merge driver has the common ancestor too: `resolve_from_base` takes a field only one side changed from that side,
and goes by `resolve` for the rest.

Its properties, checked over generated records (ATM-1436): `resolve(a, b) = resolve(b, a)`;
`resolve(resolve(a, b), c) = resolve(a, resolve(b, c))`; `resolve(a, a)` is `a` with the clocks of its fields written
before clocks written out, and merging that again changes nothing; and `resolve(a, b)` holds every field change whose
clock is the highest seen.

## 4. Where it applies

| Where two versions meet | How |
|---|---|
| A decision's writes (ADR-021) | not a meeting: a project's writes (`write_stamped`) stamp each field they set with a new clock (§1); a task made, each field without a clock of its own, so a task moved into or out of the archive keeps its own. A deletion stamps `deleted` once the stores keep deleted records (ATM-1438) |
| `atm db convert` into a store with data | each source record resolved with the store's, the result written with its clocks as they are, nothing minted, nothing deleted |
| The files' merge driver (`tasks.json`, the archive, the inbox, review folders) | each record by ID resolved with the other side's; a record on one side only kept |
| A sync, any store | the store reports each item the sync changed, as it was before and is after; atm resolves the two and writes the result, with its clocks as they are, when it differs from what the store shows |

**Why before and after is enough.** Each clone's sync restores, among the items it changed, the fields its own
version wins. When a store's merge picks the other side's value although this side's clock is higher, this clone puts
its value back; when it picks this side's although the other's is higher, the other clone puts its value back at its
own sync. After each clone has synced once more, every clone holds the highest clock of every field. The correction is
written with its original clock, so a clone writing it again writes the same: it stops there.

**Writing as recorded.** atm-lib's `write_records` writes records with their clocks as they are (convert and
settling), beside `write_stamped`, which stamps. No store's name appears above its own module.

## 5. Following a store switch

**Two facts.** The committed config (`.agentic-task-manager/config`, `store = …`) names the project's store. The
clone's own state records where its data is: the store's key, and the clone's ID (§1).

**When they differ**, atm follows, under the project's lock, before the command that noticed:
1. If the store the clone is on has an older format, migrate it (`atm db migrate`'s step).
2. Convert into the named store as `atm db convert` does (§4: resolved, as recorded).
3. Record the new store as the clone's, last. A failure before leaves the clone on its old store; the next try
   repeats the conversion, which `resolve` makes harmless.

**After a pull**: the checked-out config names another store. Any command follows (atm reads the config on every
command).

**Before a pull**: `atm sync` fetches the branch's upstream and reads its config there. When it names another store,
the clone follows at once without touching git: its data carried into the new store, its record changed, its old
data files put back as `HEAD` has them (their changes are in the new store now), so the pull goes in cleanly; a
local note says it is following the upstream's switch, and atm says once: "the project moved to sidedb: pull when you
can". Unpushed commits of the clone that change the old files the switch removes are carried too, and atm says the
pull will meet their deletion: take the remote's.

**The old store's local copy** stays, read-only, until the new store has synced once, then is cleaned up.

**As built (ATM-1439).** The clone's record is a `data` entry of its local record (`DataLocation`: the stores its data
is in, and `since`, the commit whose config named them when the clone moved there: a conversion's commit, the
upstream commit it followed, `HEAD` at its first sync). It is written when the clone's data first syncs with a remote
(until then it is all in git, and the config says where), by `atm db convert`, and by following. A switch is told
from a mere difference by history:
- **Opening** (`store_switch::follow_checked_out`, its rule `opening_step`): a config naming other stores than the
  record is followed only when `since` is in `HEAD`'s history, so the config is newer. An older branch or worktree, or
  a followed switch not pulled yet, opens on the record's stores, writing nothing; a config naming stores this atm
  hasn't too.
- **`atm sync`** (atm-lib's `sync::sync_with_upstream`, its rule `follows_upstream`): it fetches the branch and follows
  the upstream's config only when it changed since the merge base of `HEAD` and the upstream, so a switch only `HEAD`
  has (the clone's own conversion, not pushed yet) stays. Following carries only the parts whose store changes,
  refusing unreadable reviews as a conversion does, and puts back exactly the files of the stores it left as `HEAD`
  has them (`put_back_as_head`: new files, staged or not, gone), so the pull goes in cleanly. `--json` says what it
  followed (`followed`).
- A rewrite (an amend, a rebase, a squash merge) can leave `since` out of the history: whenever the config names the
  record's stores and `since` is missing or no longer in `HEAD`'s history, `HEAD` is recorded as `since` (it names
  those stores too), so the clone keeps following. A record with no commit never follows by itself.
- Opening removes nothing, so it carries what it can read and leaves an unreadable review's folder on disk, not
  deleted (nothing reads it once the project is on another review store); only `atm sync`, which puts files back,
  refuses while a review can't be read.
- A review both clones changed is merged, not replaced (ATM-1467): the target review store syncs first, then each
  review it holds too is merged with the carried copy from their common ancestor by the review folders' own merge
  (`atm_review::merge::merge_copies`, the merge driver's `merge_review` and `merge_comments`): what each side changed
  kept, each side's comments, IDs both gave renumbered. The ancestor is the review as git has it at the merge base of
  `HEAD` and the upstream (`atm sync`), or at the record's commit (opening, and `atm db convert`, which takes `HEAD`
  when the clone has no record yet) (`ReviewStore::at_commit`). With none (the review not in git there), the later
  copy's header and resolutions win, the carried copy's when both were updated in the same second, and both copies'
  comments are kept.
- Each decision is made again under the record's lock before anything is carried.
- While the project is open on other stores than its checked-out config names, another store's leftover files
  (`Problems::left_over`) are no problem; the store's other problems still are.

The old local copy is left where it is; its clean-up is still to come. A clone on an older format is carried as its
store reads it (the task files' reader reads every format atm wrote).

**`atm db convert`** is the decision: the clone where it runs converts and commits the config, and every other clone
follows. Run in a clone already following, it does nothing more than following did.

**Two clones switching to different stores at once**: their config commits conflict in git; whatever the user keeps
is followed by every clone.

## 6. What a store needs before use

Each store says, before a clone follows into it (`StoreReadiness`, atm-db): **ready**; **needs another atm** (a store
this build doesn't have: its key unknown); **needs the user** (a step only they can take: what, and how, in words).

A clone that can't follow stays on its store and keeps working, its writes safe by §3 and §4. It says what is needed:
- `atm sync` and `atm project status`: one line, "this project moved to laterdb: update atm to follow it", or the step;
- agents: the same line on stderr after every command, so a loop doesn't go on unknowing;
- the dashboard: an item in what needs you, with what to do.

atm never installs, fetches or runs anything for a store by itself (the security document's rule).

**As built (ATM-1440).**
- `StoreNeed` (another atm, or the user's `UserStep`) is atm-db's. `StoreRegistry::need(key)` is none for a ready
  store, another atm for a key with no factory, the user's step for one registered with `require_step`. Opening a
  store with no factory says the same ("this project is on laterdb, which this atm doesn't have: update atm"), for the
  review store too, never listing the stores this atm has, which read as a typo to fix.
- atm-lib's `StoreSwitch` names the stores the project moved to, the one that isn't ready (`StorePart`, the task
  store's need first unless the review store needs another atm), where the clone saw it (`SwitchOrigin`: upstream, or
  checked out), and what it needs. Its line is what every place says, made once in atm and served as it is with the
  need, never the keys: a key is named only when it looks like one (lowercase letters, digits and `-`, at most 32
  characters, `plain_store_key`), else "a store this atm doesn't know". Seen upstream, it adds "before you pull".
- When a switch waits and the store the clone is on has no data (the pull removed its files), a command that fails
  says the switch's line alone, never the store's advice to start a new task list.
- A clone learns of a switch it can't follow in two ways:
  - Opening (`follow_checked_out`, which now returns it with the config) finds a checked-out config newer than the
    record's commit, naming stores that aren't ready.
  - `atm sync` (`follow_upstream`) finds an upstream switch since the merge base to such stores, and records it in the
    local record (`upstream_switch`). It also records where the data is when the record didn't say yet, so the pull
    that brings the switch leaves the clone on its stores instead of failing to open.
- `Project::store_switch()` reads either, while the stores still aren't ready. An atm updated since stops saying it,
  and the next sync follows.
- It is shown in four places:
  - `atm sync` prints the line, with `waiting` in its JSON.
  - `atm project status` prints it first, with `store_switch` in its JSON.
  - Agents get it on stderr after every command (`atm: this project moved to laterdb: update atm to follow it`).
  - The dashboard shows it from the project summary's `store_switch`: counted in what needs you everywhere
    (`needsYou()`), said above the list in its menu, and above the zoom shell's project level; not a stop of queue
    mode, as there is nothing in atm to open for it.

## 7. Limits

- **One field edited in two clones at once** keeps the later clock's value: a text merged character by character
  today (sidedb) gives way to one whole version.
- **Clocks far apart** between clones that haven't synced can order their edits wrongly; synced once, the hybrid clock
  removes it (§1).
- **Keys**: two offline clones can give one key to different tasks; the existing clash rule renumbers one at a sync.
- **A switch to a store this atm lacks, pulled anyway** (ATM-1440): the switch removes the old store's files, so a
  change the clone committed before the pull is only in git's history once the pull takes the deletion, and following
  later, with an atm that has the store, carries nothing of it. `atm sync` says to update atm before you pull, which
  keeps everything; carrying from the clone's last commit that had the files is a follow-up.

## 8. Tests

- The scenarios (ATM-1434): CompMD's sequence; offline; back and forth; a switch after and before a pull; a store this
  atm lacks; reviews.
- `resolve`'s properties over generated records, and the old-record cases (ATM-1436).
- Per store: its sync's before-and-after report, the merge driver's resolve, settling written with clocks unchanged
  (ATM-1438).
- Following: the lock, a failure halfway, a second follow doing nothing (ATM-1439).
