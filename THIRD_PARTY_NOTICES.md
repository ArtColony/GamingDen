# Licence inventory and third-party notices

GamingDen is licensed the way [pscat](https://github.com/PSCatLabs/pscat) is: the code
under **MIT OR Apache-2.0**, at your option ([LICENSE-MIT](LICENSE-MIT),
[LICENSE-APACHE](LICENSE-APACHE)), and the images and the look and feel under
**CC0-1.0** ([LICENSE-CC0](LICENSE-CC0)), a public-domain dedication (owner decision,
2026-12-24). This page says which file is under which terms. The first row that matches a
path applies.

| What | Paths | Terms | Copyright |
|---|---|---|---|
| Tests kept beside a room or a game | `rooms/*/tests/`, `games/*/tests/` | MIT OR Apache-2.0 | Jerome Banks and the GamingDen contributors |
| Characters: the drawings, their programs and descriptions | `cast/` | CC0-1.0 | dedicated to the public domain by Jerome Banks (see "Copies from psavatar") |
| Rooms: the scene art and its programs | `rooms/` | CC0-1.0 | dedicated to the public domain by Jerome Banks and the GamingDen contributors |
| Board themes: colours, materials, type choices | `games/*/themes.ps` | CC0-1.0 | as above |
| Pictures and films, and the programs written to draw them | `gallery/`, `films/`, `site/diagrams/` | CC0-1.0 | as above |
| The site's pictures, films, mark and stylesheet | `site/assets/`, except `site/assets/site.js` | CC0-1.0 | as above |
| Vendored pscat libraries | `lib/oop.ps`, `canvas.ps`, `events.ps`, `timeline.ps`, `functional.ps`, `aspect.ps` | MIT OR Apache-2.0 | Copyright (c) 2026 Jerome Banks and the pscat contributors |
| Vendored psavatar drawing library and its reference | `lib/core.ps`, `lib/expressions.ps`, `lib/features/`, `lib/styles/`, `docs/schemas/` | MIT OR Apache-2.0 | Copyright (c) 2026 Jerome Banks (see "Copies from psavatar") |
| Everything else: the application, `sdk/`, game rules, strategies and boards, personas, policies, the host, scripts, tests, documents, the site's pages and script | all other paths | MIT OR Apache-2.0 | Copyright (c) 2026 Jerome Banks and the GamingDen contributors |

## What CC0 covers here

- It covers the art and the visual design, so a picture of the running application is CC0
  although the code that drew it is MIT OR Apache-2.0. The dedication of a picture does
  not relicense that code, or the libraries an art program calls.
- It grants no rights in the names GamingDen, pscat, psanim or psavatar, or in their
  logos as marks.
- It does not cover fonts. Pictures are drawn with the fonts built into pscat, which keep
  their own licences (pscat's `THIRD_PARTY_NOTICES.md`). No font file is in this
  repository, and the site uses the reader's own fonts.
- The sound effects of `gallery/films/pitch.mp4` are synthesised by psanim. There are no
  recordings, voices or sampled sounds.

## Copies from psavatar

`lib/core.ps`, `lib/expressions.ps`, `lib/features/`, `lib/styles/`, `docs/schemas/`,
`cast/companion`, `cast/concierge` and `cast/machine` are copies from
[psavatar](https://github.com/PSCatLabs/psavatar) at the commit in
[lib/VENDORED.md](lib/VENDORED.md). psavatar has not chosen a licence yet. Its owner,
Jerome Banks, licenses **the copies in this repository** under the terms above (owner
decision, 2026-12-24). That says nothing about psavatar's own repository.

## Not in this repository

- **Rust dependencies** of `host/` (`host/Cargo.lock`) are downloaded when it is built and
  keep their own licences. A packaged binary would have to carry their notices; GamingDen
  does not ship one yet.
- **pscat and psanim** are installed from their own releases under their own terms.

## Contributions

What you contribute is licensed the way the table licenses that kind of file. Do not add
third-party material (images, fonts, sounds, code) without its source and licence in this
page.
