# ADR 0006: Trust model for 0.1: trusted local packages, host-enforced budgets

Status: accepted, 2026-12-22. Decided by the architect.

## Context

INIT.md section 8: "Treat downloaded PostScript as untrusted executable code ... Do not
rely on cooperative PostScript policies for security ... If a robust sandbox is not yet
available, restrict the prototype to trusted local packages and clearly document that
limitation; do not market it as safe for arbitrary downloads."

The runtime (ADR 0002) is one PSCat interpreter. Every package entry file is `run` inside
it. `gd-load-package` gives a package its own dictionary, which is a namespace, not a
boundary: PostScript code can walk the dictionary stack, read `userdict` and redefine
names. PSCat does not enforce dictionary or array access flags (pscat #1790, #1791), so
capability-scoped dictionaries are not available either.

## Decision

For GamingDen 0.1:

- **All packages share one interpreter and are trusted local code.** A package can read
  and modify another package's data and the application's.
- **The host still enforces**, per runtime contract section 9:
  - step and time budgets per call (200 M steps and 2 s for a dispatch, 400 M steps and
    2 s for a paint) and a 512 MiB interpreter memory limit;
  - file reads confined to the application root and the user package directory;
  - no file-write, network or process operator in the interpreter;
  - manifest validation (ids, versions, required fields, entry path inside the package,
    no symlink out);
  - service capability grants: `gd.request` raises `invalidaccess` for a service that is
    not granted, and `limitcheck` above 32 requests in flight.
- **Per-package isolation is future work** and a requirement on Agora Stage (AG-09):
  either one interpreter per package with a message bridge, or capability-scoped
  dictionaries once the engine enforces access flags.
- GamingDen 0.1 must not be described as safe for arbitrary downloaded packages.

## Consequences

- A malicious package cannot write files, open sockets or read outside the roots, and
  cannot hang the host past the budgets. It **can** corrupt game state, read another
  character's in-memory data, issue any service request the application is granted
  (including `memory forget` and `storage put`), and spend the inference budget.
- Service grants are per application in practice, since any code in the interpreter can
  call `gd.request` with any granted service. A manifest's `requires.services` is
  therefore a declaration checked at load, not a per-package enforcement boundary.
- Installing a package from an unknown source is equivalent to running its code with the
  application's privileges. The catalog UI and docs must say so.
- The full threat model, the list of what is and is not enforced and the required tests
  are in [../security.md](../security.md).

## Evidence

- [../contracts/runtime.md](../contracts/runtime.md) section 9.
- [../audit/compatibility.md](../audit/compatibility.md): row "Sandbox and quotas:
  released: step, time and memory limits, read roots; no write or network operators".
- pscat #1790 "Dictionary readonly/noaccess is not enforced", #1791 "executeonly/noaccess
  arrays and strings can still be read" (open at audit time).
