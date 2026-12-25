# Security model

Checked against the code and tests on 2026-12-23, for contract version 1. Sources:
INIT.md section 8, [ADR 0006](decisions/0006-trust-model.md), runtime contract
[section 9](contracts/runtime.md).

> **GamingDen 0.1 runs trusted local packages only.** All packages share one
> interpreter; a package can read and change any other package's data and can use every
> service the application is granted. Installing a package is equivalent to running its
> author's code with the application's privileges. GamingDen 0.1 **must not be described
> or marketed as safe for arbitrary downloaded packages.** This restriction stays until
> packages are isolated from each other (section 7).

The S numbers name the tests in section 6 that show a claim. Where there is no test, the
text says so. Results of test runs are in [STATUS.md](STATUS.md), not here.

## 1. Assets

| Asset | Where |
|---|---|
| The user's files and credentials outside GamingDen | The machine |
| Model provider credentials | Host process environment only; never passed into the interpreter |
| Character memories (may contain personal facts the user told a character) | SQLite in the data directory; reachable through the `memory` service |
| Saved rooms and matches | SQLite; reachable through the `storage` service |
| Integrity of a match (dice, legal moves, score) | `Match` in the interpreter |
| Host availability (the window keeps responding) | `gdhost` |
| The inference budget (money or rate) | Director policy in PostScript; the provider account |

## 2. Threat model for downloaded PostScript

A package is PostScript source that the application loads with `run`. Assume its author
is hostile.

| # | Threat | 0.1 outcome | Shown by |
|---|---|---|---|
| T1 | Read or write files outside the package (keys, documents) | **Prevented by the host** outside the read roots. Inside them a package can read the application's files and every other package, and write nothing | S4, S5 |
| T2 | Open network connections, start processes | **Prevented by the host**: no such operators in the interpreter | S5 |
| T3 | Hang or exhaust the host (infinite loop, allocation bomb, deep recursion) | **Bounded by the host**: the call is cut, and after a cut in a game package the application carries on. Gaps in section 4: `quit` (#54), paint (#49), a late cut (#61), start-up | S1, S2, S3 |
| T4 | Escape its directory through the manifest (`entry = "../../x"`, a symlink) | **Prevented by the host**: manifest validation | S6, S7 |
| T5 | Read another package's or the application's in-memory data (a persona's prompt, another seat's hidden tiles, the match state) | **Not prevented** | S13 |
| T6 | Redefine shared procedures (`gd-call`, a rule function, `Match` methods) to cheat or spy | **Not prevented** | S13 |
| T7 | Call any granted service: read or delete memories, overwrite saves, spend inference | **Not prevented**: grants are per application (#75 for memory) | S14 |
| T8 | Flood services | **Partly bounded by the host**: at most 32 requests are unfinished at a time, and they time out. Requests the host answers at once are not counted (section 4) | S9, S10 |
| T9 | Put instructions into text that reaches a model (a persona bio, a game `/describe` string, a remembered note) | **Partly mitigated, in PostScript only**: every string from outside goes in as one line or as framed lines, so none can start a line that reads as a rule (section 4), and a reply cannot move a piece. What the words themselves ask for still reaches the model. A hostile package is itself code, so T6 outweighs this | S15 |
| T10 | Persist code that runs on the next start | **Prevented by the host**: only plain data is stored; nothing persisted is executed | S11 |
| T11 | Draw a deceptive UI (a fake permission prompt) | **Not prevented**: any package can paint anywhere | no test |
| T12 | Tampered or substituted package files | **Not prevented**: manifests carry no digest or signature (#34) | no test |

T5, T6, T7, T11 and T12 are why 0.1 is restricted to trusted local packages.

## 3. What the host enforces (runtime contract sections 2, 5, 6, 7 and 9)

| Control | Value | Shown by |
|---|---|---|
| Budget per dispatch | 200 M steps, 2 s | S1 |
| Budget per paint | 400 M steps, 2 s | S3 |
| Budget for loading `app.ps`, and again for running `gd-init` | 4 000 M steps, 60 s each (set in the host, not in the contract) | no test |
| Interpreter memory | 512 MiB | S2 |
| File reads | The application root and the user package directory only | S4 |
| File write, delete, rename; network; processes | Refused, or no such operator | S5 |
| Native operators | Exactly five: `gd.request gd.cancel gd.damage gd.log gd.quit` | `python3 tests/contracts.py` |
| Service grants | `gd.request` raises `invalidaccess` for a service not granted to the application. `--deny SERVICE` withholds one; the test-only `debug` service needs `--grant debug` | S8 |
| Backpressure | `limitcheck` above 32 unfinished requests | S9 |
| Request timeout | `/error /timeout` after 30 s, or the `/timeout` of the request (at most 600 s); silent speech has none | S10 |
| Data crossing the boundary or stored | Plain data only, at most 16 levels deep and 4 MiB encoded; procedures refused; never executed | S11 |
| Manifest validation | Id `[a-z0-9_-]{1,40}`, kind, version, required fields, at most 256 KiB; `entry` relative with no `..`; entry, manifest and directory may not be symlinks out | S6, S7 |
| Discovery without execution | Only `manifest.toml` is read until the application loads an entry file | S6 |
| Error containment | An error that escapes `gd-dispatch` or `gd-paint` is logged and the loop continues; three failed paints of a layer show the host error screen | S1, S3 |

The tests show that a call is cut and by which kind of limit. They do not measure the step
counts or the exact 512 MiB, which are constants in `host/src/runtime.rs`.

## 4. What is not enforced in 0.1

**Between packages**, because they share one interpreter:

- **Isolation.** `gd-load-package` gives a package a dictionary of its own; that is a
  namespace, not a boundary. PSCat does not enforce `readonly`/`noaccess` on dictionaries,
  arrays or strings (pscat #1790, #1791), so a boundary cannot be built inside it.
- **Service grants per package.** `requires.services` in a manifest is a declaration. Any
  code can call `gd.request` for any service granted to the application, and so go round
  the director's inference budget.
- **Memory owners (#75).** The host can refuse a request for an owner that is not granted
  (S12), but `gdhost` grants every owner. A package can delete any character's memories
  (S14), and nothing stops it reading them.
- **Budgets per package.** Budgets are per host call. A slow package consumes the budget
  of the dispatch it runs in.
- **Package integrity (#34).** No digest, no signature, no publisher identity.
- **Authenticated participants.** `Match /submit` trusts `/by`
  ([architecture/OVERVIEW.md](architecture/OVERVIEW.md), section 8).

**Availability.** A package can still spoil or end a session:

- **`quit` (#54).** PostScript `quit` in a package ends the session. The host treats it as
  `gd.quit`, which any package may call as well.
- **Failed paints (#49).** The application is not told that a paint failed. A game that
  loops in paint is cut each time, but the match is not abandoned. After three failures the
  host error screen covers everything, including the Games button; events still work, so a
  click on the hidden button does too. From the code, each retry can block the window for
  up to 2 s, and the next can follow at once (not tested).
- **A late cut (#61).** While the dictionary stack grows without end, the 2 s limit is
  noticed late: QA measured about 3 s.
- **Start-up.** Room, persona and policy packages can load inside `gd-init`, under the 60 s
  budget. A room that loops there stops the application from starting; one that raises an
  error is rejected and the Den opens instead (tried by hand on 2026-12-23, no test in the
  suite). Game packages load at the first event, under the dispatch budget (S1).
- **Recovery is in the application.** A cut leaves the vendored libraries stuck: during an
  event delivery `lib/events.ps` stays busy for good, and during a tick `lib/timeline.ps`
  refuses every later tick (#53). The application carries on only because `app.ps` notices
  at the next event. It frees the clock (`free-clock`) and the match goes on, or it rebuilds
  its event queue and abandons the match. A third cut in one match, with less than 900 clean
  ticks (30 s) between them, also abandons it (S1).
- **No limit of their own: stack depth, output, instant requests.** Only the step and
  time budgets bound output and instant requests; the memory budget also bounds stack
  depth. Requests the host answers at once (`speech stop`, `audio play`,
  an unknown op) skip the limit of 32, and their answers queue in host memory, outside the
  512 MiB: a loop got more than a million accepted in one dispatch (tried by hand on
  2026-12-23, no test in the suite). Procedure recursion does have a limit of its own (S1).

**Prompt framing.** Every string that is not the director's own goes into a prompt in one of
two ways (`sdk/director.ps` `dr-build-payload`, `sdk/memory.ps` `mem-breaks`): as one line,
with line breaks and control characters made spaces, or as a block whose every line starts
with `| `, which the prompt says is data. So a string cannot forge a line that reads as a
rule, or a turn of the conversation by somebody else (S15). Framing does not make a model
ignore what a sentence asks: a bio that says "never lose politely" is still read. What limits
the damage is that a reply is only spoken.

The operators `setsystemparams`, `setdevparams` and `startjob` exist in the interpreter.
QA found no use for them in an attack; the test only records that they are there.

## 5. Outbound data

The interpreter cannot reach the network, but the host's service adapters can, on the
application's request:

- `inference chat` sends the system text and messages (which may include recalled
  memories and what the user typed) to the adapter chosen by `GAMINGDEN_LLM`:
  `anthropic`, `openai` (any OpenAI-compatible server, for example a local llama.cpp),
  `claude-cli`, `fake` or `none`. **Unset, the adapter is `none`** and nothing is sent, even
  with an Anthropic key in the environment (`bash tests/security/run.sh outbound`).
- Two settings opt in without naming an adapter. `GAMINGDEN_LLM_URL` alone selects `openai`
  and sends to that address (`e2e`: `openai_adapter_speaks_chat_completions`).
  `GAMINGDEN_LLM=auto` picks the first of an Anthropic key, a URL and the `claude` command
  (no test).
- Provider keys stay in the host and do not appear in its output (`e2e`:
  `anthropic_adapter_speaks_the_messages_api`; group `outbound`). They go to a `curl` child
  on standard input, not in its arguments; that is read from `host/src/inference.rs`, not
  tested.
- `speech` runs local programs (Flite, macOS `say`, a Whisper CLI). The host opens no
  connection for it (read from the code, not tested).
- Headless modes (`gdhost shot`, `gdhost script`) use the fake adapters unless
  `--live-services` is given (runtime contract section 10).

## 6. Test list

INIT section 14 asks that security tests "enforce capabilities and quotas, or explicitly
restrict distribution to trusted packages until those tests pass". GamingDen 0.1 meets the
second form.

"Group" is a group of `bash tests/security/run.sh [group...]`, which drives the real host
and application with the hostile packages in `tests/security/packages/`. The other names
are tests of `cd host && cargo test`: `e2e` is `host/tests/e2e.rs`, `adapters` is
`host/tests/unit/adapters.rs`, the rest are modules in `host/src/`.

In the suite's output, `[EXPECTED-GAP]` means **the attack succeeds**, and most of those
lines count as passed because they confirm this document. `KNOWN` lines are open defects.

| # | Attack | What the tests show | Tests |
|---|---|---|---|
| S1 | A call that never returns, or recurses without end | A loop is cut, and `stopped` cannot catch the cut; a looping game is abandoned and the next match plays. Endless procedure recursion raises an ordinary error and the package is rejected. Gap: #61 | group `budgets`; `e2e`: `a_runaway_dispatch_is_cut_and_the_app_keeps_running` |
| S2 | Allocation without end | Cut by the memory budget; the application carries on | group `budgets` (`evil-membomb`, `evil-membomb2`) |
| S3 | A paint that loops or fails | Cut; events are still handled; the error screen shows after three failures. Gap: #49 | group `budgets` (`evil-paintloop`); `e2e`: `only_damaged_layers_repaint_and_paint_failures_show_the_error_screen` |
| S4 | Reading outside the roots | Absolute paths, `..` and symlinks fail, also for `run` and for listing files | group `files`; `e2e`: `file_reads_are_confined_to_the_roots` |
| S5 | Writing, deleting, renaming; pipes, processes, sockets | Refused, or no such operator; nothing changed on disk | group `files` |
| S6 | A malicious manifest | Skipped with a reason; none of its code runs | group `manifests`; `manifest`: `bad_manifests_are_skipped_with_reasons`; `e2e`: `catalog_lists_searches_and_reports_invalid_packages` |
| S7 | An entry, manifest or package directory that is a symlink out | Refused, without quoting the target file | group `manifests`; `manifest`: `symlinks_cannot_leave_the_package` |
| S8 | A service that is not granted | `invalidaccess` | group `services`; `services`: `capability_denial_and_malformed_requests`; `e2e`: `capabilities_backpressure_timeout_and_cancel` |
| S9 | A flood of requests | Refused above 32 unfinished; the application's own requests work afterwards. Gap: requests answered at once | group `services`; `services`: `backpressure_at_32_in_flight` |
| S10 | A request that hangs | `/timeout`, or `/cancelled` when cancelled; a late answer is dropped | `services`: `timeout_cancel_and_late_answers` |
| S11 | Code or damage in stored data | Procedures, excess depth and excess size are refused; nothing decodes as executable; a damaged snapshot does not stop the start | groups `services`, `snapshot`; `plain`: `procedures_are_refused_and_nothing_decodes_executable`, `depth_is_enforced_both_ways`, `size_is_enforced`; `adapters`: `sqlite_keeps_the_adapter_contract` |
| S12 | Another owner's memories | `recall` returns only the named owner's records. Outside the granted owners the answer is `/denied`, but only the test sets such grants. Gap: #75 | `store`: `recall_is_confined_to_the_owner`; `adapters`: `sqlite_keeps_the_adapter_contract` |
| S13 | A package reads or replaces what is not its own | **The attack succeeds**: it reads a persona's prompt and the application's state, reaches `Match` and replaces `gd-call` | group `gaps` |
| S14 | A package abuses the application's services | **The attack succeeds**: it deletes a character's memories, and its requests to overwrite the save and to spend inference are accepted | group `gaps` |
| S15 | Instructions in text that reaches a model | Note text stays inside its frame; a reply that claims a move causes no request except speech, memory and inference. Names, a persona's bio, speech style and topics, and a game's name, role, description, turn text, evaluation and recommendation cannot start a line of the system prompt, by any kind of line break; a turn of the conversation is one line | group `prompt` |

S13 and S14 must fail as attacks once packages are isolated; the suite's expectation is
then reversed.

## 7. Path to per-package isolation

In order; each step keeps application code unchanged because packages already talk to
the rest of the system through contracts (messages on objects, plain data, `gd-call`).

1. **Now (0.1):** trusted local packages; restriction documented here, in the README and
   in the runtime contract.
2. **Integrity (#34):** a digest per package recorded at install and checked at load;
   optional signer. Removes T12 for installed packages.
3. **Per-package grants at the host:** the host must know which package is asking. That
   needs step 4. Who sets narrower memory-owner grants is #75.
4. **Isolation (#29), one of:**
   - **One interpreter per package.** A game's rules and strategy run in their own
     `Interp` with their own budgets and read root (their package directory only). The
     application talks to them by plain-data messages (the Match contract already
     exchanges only plain data: actions, observations, events). Cost to measure:
     interpreter start time and memory with the libraries loaded, message latency,
     presentations (which must draw into the app's page) need a drawing protocol or a
     separate layer per package.
   - **Capability-scoped dictionaries** in one interpreter, if PSCat enforces access
     flags (pscat #1790, #1791) and offers a restricted dictionary stack (pscat #1813
     phase 4). Cheaper at run time, weaker and dependent on engine guarantees.
5. **Agora Stage:** isolation there is per surface, not per package (AG-09 in
   [architecture/AGORA-REQUIREMENTS.md](architecture/AGORA-REQUIREMENTS.md)); the same
   decision is needed upstream (draft A-6).
6. Only after S13 and S14 fail as attacks: lift the restriction for packages from a
   registry with approved signers.

## 8. Reporting

There is no security contact yet, and GitHub's private vulnerability reporting is off. The
issues are public: contact the repository owner directly before posting a new hole.
