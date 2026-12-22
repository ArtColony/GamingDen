# ADR 0007: Persistence: plain-data snapshots, an append-only game log, memory as a service

Status: accepted, 2026-12-22. Decided by the architect.

## Context

INIT.md section 5: "Persist explicit data dictionaries and schema-versioned snapshots
rather than arbitrary interpreter heaps. Reload code from pinned packages ... Use an
append-only event history plus snapshots where useful; distinguish deterministic game
events from nondeterministic social events. Never execute persisted data as code."
Section 6: "Memory is a reusable service, not an opaque prompt transcript. Start with
SQLite ... structured records/full-text retrieval."

## Decision

1. **Snapshots are plain data.** `gd-save` returns a dict of integers, reals, booleans,
   `null`, strings, literal names, arrays and dicts with name or string keys, at most 16
   levels deep and 4 MiB encoded. No procedures, file objects, `oop.ps` objects or marks.
   The host stores it as JSON in SQLite (a name is `{"$n":"x"}`). On start the snapshot
   is handed back to `gd-init` as `config /snapshot`; there is no separate restore call.
2. **Every snapshot carries `/schema`** (int). Old snapshots are migrated in PostScript
   (`gd-migrate` in the kernel). Game states and match snapshots carry their own
   `/schema` and the game's version.
3. **No interpreter heap image is ever written.** Code is reloaded from packages at
   their recorded versions; objects are rebuilt from data.
4. **Persisted data is never executed.** The decoder produces literal values only.
5. **The game log is append-only and records chance.** Each applied action is an entry
   `<< /seq /actor /by /action /events >>`; chance outcomes are entries like any other.
   The match PRNG is a 31-bit LCG written in PostScript with its state in the snapshot.
   `Match /replay` rebuilds a match from `/config`, `/seats` and `/log` alone, forcing the
   recorded outcomes, and must reach the snapshot's `/state`.
6. **Deterministic and social records are separate.** Game log entries are the
   deterministic record. RoomEvents for speech text and entries are appended to the room
   log marked `/deterministic false`.
7. **Memory is a host service** (`memory`: `remember`, `recall`, `forget`, `list`,
   `export`) over SQLite with full-text search. Records are structured (owner, kind,
   subject, text, data, importance, visibility, provenance, timestamps). The user can
   inspect, correct, export and delete with `gdhost memory ...`. Recalled text is quoted
   into prompts as data, never as instructions. No vector database in 0.1.

Contracts: [runtime.md](../contracts/runtime.md) sections 2, 5, 6;
[pkboardgame.md](../contracts/pkboardgame.md) section 3;
[social.md](../contracts/social.md) sections 2, 5, 6.

## Consequences

- A save can be read, diffed and repaired with ordinary JSON tools, and exported to
  another store (the basis of
  [../architecture/AGORA-MIGRATION.md](../architecture/AGORA-MIGRATION.md) section 2).
- Anything not put into the snapshot is lost on restart: timeline positions, half-played
  animations, in-flight service requests. Restore resumes from the last settled state
  (`/sync` on the presentation, pkboardgame section 5), not mid-animation.
- Each stateful library must write and read its own plain-data form. That is more code
  than serialising objects, and each form needs a migration when it changes.
- Replay depends on the rules version. A snapshot records `/game-version`; replaying an
  old log under changed rules can diverge. The stored `/state` remains authoritative and
  replay is a verification, not the restore path.
- The 4 MiB limit bounds a room snapshot, which embeds the active match and its log.
  Long matches and room histories must be kept in storage logs, not in the snapshot.
- `gd-migrate` only goes forward. Rollback after a package upgrade needs the pre-upgrade
  snapshot to be kept (work item GD-41).
- Memory quality (what is recalled) is limited to full-text match in 0.1. Semantic recall
  can be added behind the same `recall` op.

## Evidence

- No probe was needed; this is a design constraint from INIT. The supporting fact from
  the audit is that the released PSCat has no object serialisation (pscat epic #1813
  items 2.3 and 2.4 are open), so heap or object persistence was not available anyway.
- Tests that must hold this decision (see [../testing.md](../testing.md) and
  [../STATUS.md](../STATUS.md) for what exists): save, kill, restart, exact state;
  replay equals snapshot; a snapshot containing a procedure is rejected at the boundary.
