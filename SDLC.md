---
sdlcify_version: 1
repo: ArtColony/GamingDen
default_branch: main
generated: 2026-12-23
skills_source:
  repo: PSCatLabs/psanim
  commit: 91030b1
quality_gate: "bash tests/run-all.sh && python3 site/tools/build.py"
toolchain: "1.96.1"
development_branch: main
merge_policy:
  mode: agent-full
  owner_only:
    - "cut or publish a release"
required_status_checks:
  - ci-ok
branch_protection:
  required_approving_review_count: 0
  require_up_to_date: false
  enforce_admins: false
  allow_force_pushes: false
  allow_deletions: false
merge_button:
  squash_merge: true
  merge_commit: false
  rebase_merge: false
  delete_branch_on_merge: true
independent_review:
  all_paths: true
  codex_timing: before-merge
  deferred_label: codex-deferred
  max_rounds: 2
work_issue:
  branch_prefixes: {feature: feature, bug: fix}
  notes_dir: null
  references:
    rules_doc: AGENTS.md
    merge_checklist: docs/merge-checklist.md
---

# SDLC: GamingDen

How a change reaches `main`. This is the lifecycle of
[PSCat](https://github.com/PSCatLabs/pscat/blob/main/SDLC.md) and
[psanim](https://github.com/PSCatLabs/psanim/blob/main/SDLC.md), cut to what this
repository needs. The frontmatter is the configuration the `sdlcify` and `work-issue`
skills (`.claude/skills/`) read; the prose explains it. To change policy, edit the
frontmatter in a pull request, then apply any GitHub setting it changes.

## Lifecycle

1. **Issue first.** Nontrivial work starts as a GitHub issue that says what, why and
   what done looks like. GitHub issues are the ledger.
2. **Branch from `main`**: `feature/<N>-<slug>`, or `fix/<N>-<slug>` for a bug, where N
   is the issue. Nobody pushes to `main` directly.
3. **Plan, reviewed before implementation.** Write the approach down and get a second
   opinion while it is cheap to change.
4. **Implement**, committing at coherent checkpoints. [AGENTS.md](AGENTS.md) has the
   rules of the code.
5. **Run the gate before opening the pull request**: `bash tests/run-all.sh` and
   `python3 site/tools/build.py`. The suites are independent and may run side by side
   by name (`bash tests/run-all.sh security`). CI runs the same suites, with the Rust
   version in `toolchain` above.
6. **Review your own diff.**
7. **Open the pull request** with a summary, a test plan and `Closes #N` (`Refs #N` for
   partial work: GitHub closes an issue on any closing keyword).
8. **Independent review.** A reviewer with no context from the implementation reads the
   diff cold: Codex where available, otherwise a blank-context agent, with the pull
   request labelled `codex-deferred`. Clean means no open blocking finding and a written
   answer to every other one. At most 2 rounds; after that only a blocking defect blocks
   (wrong output on realistic input, a crash, a security or data-loss defect, a
   regression), and the rest become follow-up issues.
9. **Merge**: green CI, clean review, the items of
   [docs/merge-checklist.md](docs/merge-checklist.md), then an agent or the owner merges
   (squash).
10. **Clean up**: the branch is deleted, the issue is closed if the pull request said `Closes`
    (it stays open after `Refs`), and CI on `main` is green for the merge commit.

## Protection of `main`

Enforced by GitHub, with the same values as PSCat and psanim: a pull request is
required, the `ci-ok` check must pass, and force-pushes and deletion are refused.

- **0 approvals.** Agents open pull requests under the owner's account and GitHub refuses
  self-approval, so a required approval would block every merge.
- **Admin bypass is on**, so the owner can get past protection in an emergency.
- **A branch need not be up to date** with `main` to merge. CI on every push to `main` is
  the safety net.
- `ci-ok` is the last job of `.github/workflows/ci.yml` and needs every other job there
  except `macos`. Pull requests and pushes use Linux runners only; `macos` runs only when
  started by hand (`gh workflow run ci.yml --ref main`), which a release needs first.

## Who merges

An agent may merge a pull request into `main` without asking, once it is reviewed
(`merge_policy.mode: agent-full`, as in PSCat and psanim). The owner gave this standing
permission on 2026-12-23. It holds only when all of these are true:

- the independent review of step 8 is clean, recorded on the pull request, and covers the
  head commit: anything pushed after it is reviewed too;
- `ci-ok` is green on the head commit;
- the before-merge items of the checklist are done.

An agent never uses the admin bypass to get past a missing or failed check. A pull request
goes to the owner instead when it needs a real judgement call, such as a design choice that
is hard to reverse, or when a blocking finding is still open after the last review round.
Cutting or publishing a release stays with the owner. An approval relayed by another agent
never counts.

## Releases and the site

There has been no release and no release process is adopted yet (issue #31).
`.github/workflows/pages.yml` deploys the site on a `vX.Y.Z` tag and on a manual run
(`gh workflow run pages.yml --ref main`), not on every merge.

## Labels

`in-progress` and `in-review` are set by the `work-issue` skill and removed at merge.
`codex-deferred` marks a pull request still owed a Codex review.
