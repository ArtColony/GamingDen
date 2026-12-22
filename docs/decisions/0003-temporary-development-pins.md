# ADR 0003: Temporary development pins for unreleased upstream PostScript

Status: accepted, 2026-12-22. Decided by the architect. **Temporary: must be reversed
before a stable GamingDen release.**

## Context

INIT.md section 3: "Use released versions by default ... Do not silently depend on main,
unpublished local patches or floating git dependencies in a GamingDen release ...
Temporary development pins must be explicit and removed before stable release."

The audit found two things GamingDen needs that are not in any release:

1. PSCat's `oop.ps`, `canvas.ps`, `events.ps` and `timeline.ps` exist on `main` only.
   They are not in v0.8.0. They are pure PostScript and run unchanged on the released
   0.8.0 engine (probe A). `functional.ps` and `aspect.ps` **are** in v0.8.0's `lib/`
   (checked with the GitHub contents API at `ref=v0.8.0` on 2026-12-22); they are
   vendored anyway, at main's version.
   `lib/VENDORED.md` currently says none of the six is in v0.8.0; that line should be
   corrected by its owner.
2. psavatar has no release and no tag (`publish = false`). Its character packages exist
   only on `main`.

Cutting an upstream release requires the owner: psanim's `SDLC.md` lists "approve the
release environment" under `merge_policy.owner_only`, and pscat follows the same
process (pscat #1547). An agent cannot publish one.

## Decision

- **Engine:** pinned to the released crate, `pscat = "=0.8.0"`. Not pinned to an
  unreleased commit.
- **PSCat libraries:** vendored as files in `lib/` from pscat commit
  `cea3fdc0f357480aefc929c267d68c99aa380f58`.
- **Avatar packages:** exported with psavatar's own `scripts/package.py` at commit
  `47eead1e51da605d31747353ae7ed12789fc166b` into `cast/` and `lib/` (`core.ps`,
  `expressions.ps`, `features/`, `styles/`). No Rust dependency on psavatar.
- The pins are recorded in [`lib/VENDORED.md`](../../lib/VENDORED.md) with source,
  commit and removal condition. Vendored files are never edited here.
- **GamingDen 0.1 is a development preview, not a stable release.**

Repository layout consequence (deviation from INIT section 15): `lib/` holds only
vendored upstream PostScript, because psavatar's package format requires fixed `lib/...`
and `cast/...` paths. GamingDen's own libraries are in `sdk/`.

## Consequences

- The engine in use is a released, reproducible artifact; only library source text is
  ahead of a release.
- Upstream fixes to the libraries do not arrive automatically. Updating means
  re-vendoring at a new recorded commit.
- Removal conditions (work item GD-23 in [../roadmap/issues.md](../roadmap/issues.md)):
  1. a pscat release embeds the four libraries → delete the vendored copies, raise
     `requires.pscat`;
  2. psavatar publishes versioned character packages → replace `cast/` and the psavatar
     part of `lib/` with a pinned released export.
- Both upstream requests are filed (pscat #1845, psavatar #13):
  [../audit/upstream-issues.md](../audit/upstream-issues.md).
- INIT acceptance criterion "released builds use pinned released PSCat/psanim/psavatar
  versions" is **not met** while these pins exist. [../STATUS.md](../STATUS.md) says so.

## Evidence

- [../audit/compatibility.md](../audit/compatibility.md): "Releases and pins" table;
  capability rows for `lib/oop.ps`, `lib/canvas.ps`, `lib/events.ps`, `lib/timeline.ps`
  (main-only); probe A (libraries on the released engine); probe C (three avatar packages
  in one 0.8.0 interpreter).
- psanim `SDLC.md` frontmatter, `merge_policy.owner_only`.
