# Vendored upstream PostScript (temporary development pins)

Nothing in this directory is GamingDen code. Do not edit these files; change them upstream.

| Files | Source | Commit | Released? | Remove when |
|---|---|---|---|---|
| `oop.ps` `canvas.ps` `events.ps` `timeline.ps` `functional.ps` `aspect.ps` | PSCatLabs/pscat `lib/` | `cea3fdc0f357480aefc929c267d68c99aa380f58` (main, 2026-12-21) | `oop` `canvas` `events` `timeline`: no, not in v0.8.0. `functional` `aspect` are in v0.8.0; the copies here are main's, kept in step with `oop.ps`. All six run unchanged on the released 0.8.0 engine (probe: docs/audit/compatibility.md) | A pscat release embeds them; then delete and rely on the embedded copies |
| `core.ps` `expressions.ps` `features/` `styles/` and `../cast/companion` `../cast/concierge` `../cast/machine` | PSCatLabs/psavatar, exported with its `scripts/package.py` | `47eead1e51da605d31747353ae7ed12789fc166b` (main) | No. psavatar has no release or tag | psavatar publishes versioned character packages |

Licences: [THIRD_PARTY_NOTICES.md](../THIRD_PARTY_NOTICES.md).
