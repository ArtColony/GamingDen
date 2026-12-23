# Merge checklist

GamingDen's own merge items; the policy around them is [SDLC.md](../SDLC.md).

## Before merge

1. `ci-ok` is green on the head commit, and the independent review is clean and covers that
   commit.
2. The suites that [testing.md](testing.md) ("What a change must run") names for the
   changed paths were run, and the pull request says which and with what result.
3. A visible change (board, room, character, interface, diagram, film) has a picture in
   the pull request, and someone looked at it.
4. A change to a contract in `docs/contracts/` changes the host and `sdk/` with it.
5. `lib/` and the vendored packages in `cast/` are untouched, or the change is a recorded
   move of the pin in `lib/VENDORED.md`.

## After merge

1. CI on `main` is green for the merge commit.
2. If the change touched the site, deploy it: `gh workflow run pages.yml --ref main`.
