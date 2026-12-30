# Record clocks, one merge rule, and clones following a store switch

ADR-022's design. The tasks: ATM-1436 (clocks and `resolve`), ATM-1437 (convert), ATM-1438 (the stores keep the
rule), ATM-1439 (following a switch), ATM-1440 (what a store needs). The scenarios they must pass:
`crates/atm-cli/tests/cli/store_switch.rs` (ATM-1434), five of seven failing when written.

## 1. The clock

A **hybrid logical clock** (`Hlc`, atm-common): `wall` (milliseconds since 1970, from the runtime's clock), `count`
(a counter for changes in the same millisecond), `replica` (the clone's ID). Ordered by `wall`, then `count`, then
`replica`: a total order, the same in every clone.

- **The clone's ID** (`ReplicaId`): made once, a UUID v7, kept in the clone's own state (beside where its data is,
  §5), never in the repository. Two clones never share one; a clone recloned gets a new one.
- **Ticking**: a new clock is `max(now, last) + 1` in the order above (`count` + 1 within the same millisecond), so a
  clone's clocks only go forward even when its wall clock steps back.
- **Seeing**: when a clone reads a record from elsewhere (a sync, a pull, a conversion's source), its `last` moves to
  the highest clock seen, so its next change is later than everything it has seen.
- **Far ahead**: a clock seen more than a minute ahead of the clone's wall time is taken, and atm warns once that a
  clone's clock seems off.
- **Written as text** (`1798617977910.3@01a2c5b0…`), parsed strictly; one that can't be read counts as missing (§3.3).

## 2. The record

Each record (a task, an inbox item, a review, a comment) carries beside its fields:
- `clocks`: field name → `Hlc`, for each field written since clocks came;
- `deleted`: absent, or the `Hlc` it was deleted at (a deletion is a field like any other);

as part of atm-common's Rust types, with specta, so every front end and store sees them.

A field's value and its clock always travel together. How a store keeps them is its own: the files keep `clocks` as an
object on the record; sidedb keeps each field's clock as a field of its own, written in the same change as its value,
so Loro's order picks a value and its clock together.

## 3. The merge rule

`resolve(a, b) → record` (atm-lib, pure):

1. For every field either side has, the value with the higher clock; the other's value is dropped.
2. `deleted`: the higher clock of the two, if any. A record is deleted when its `deleted` clock is higher than the
   clock of every field. A later change of any field undeletes it; an earlier one doesn't.
3. **A field without a clock** (written before clocks) takes its record's `updated_at` as its clock, with `replica`
   left empty, so any clocked change of the same instant is later. Equal clocks on both sides, possible only there,
   are settled by the values' canonical JSON, the greater winning: two clones resolving the same two old records get
   the same result.
4. A field one side has and the other doesn't is kept: absence isn't a change.

Its properties, checked over generated records (ATM-1436): `resolve(a, b) = resolve(b, a)`;
`resolve(resolve(a, b), c) = resolve(a, resolve(b, c))`; `resolve(a, a) = a`; and `resolve(a, b)` holds every field
change whose clock is the highest seen.

## 4. Where it applies

| Where two versions meet | How |
|---|---|
| A change set applied (ADR-021) | not a meeting: the change set's create, set and unset stamp their fields with a new clock (§1) |
| `atm db convert` into a store with data | each source record resolved with the store's, the result written with its clocks as they are, nothing minted, nothing deleted |
| The files' merge driver (`tasks.json`, the archive, the inbox, review folders) | each record by ID resolved with the other side's; a record on one side only kept |
| A sync, any store | the store reports each item the sync changed, as it was before and is after; atm resolves the two and writes the result, with its clocks as they are, when it differs from what the store shows |

**Why before and after is enough.** Each clone's sync restores, among the items it changed, the fields its own
version wins. When a store's merge picks the other side's value although this side's clock is higher, this clone puts
its value back; when it picks this side's although the other's is higher, the other clone puts its value back at its
own sync. After each clone has synced once more, every clone holds the highest clock of every field. The correction is
written with its original clock, so a clone writing it again writes the same: it stops there.

**Writing as recorded.** The store layer gets one generic way to write a record with its clocks as they are (used by
convert and settling), beside the change sets that stamp. No store's name appears above its own module.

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

## 7. Limits

- **One field edited in two clones at once** keeps the later clock's value: a text merged character by character
  today (sidedb) gives way to one whole version.
- **Clocks far apart** between clones that haven't synced can order their edits wrongly; synced once, the hybrid clock
  removes it (§1).
- **Keys**: two offline clones can give one key to different tasks; the existing clash rule renumbers one at a sync.

## 8. Tests

- The scenarios (ATM-1434): CompMD's sequence; offline; back and forth; a switch after and before a pull; a store this
  atm lacks; reviews.
- `resolve`'s properties over generated records, and the old-record cases (ATM-1436).
- Per store: its sync's before-and-after report, the merge driver's resolve, settling written with clocks unchanged
  (ATM-1438).
- Following: the lock, a failure halfway, a second follow doing nothing (ATM-1439).
