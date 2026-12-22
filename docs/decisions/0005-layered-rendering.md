# ADR 0005: Layered rendering in the host, not retained canvases in PSCat

Status: accepted, 2026-12-22. Decided by the architect.

## Context

INIT.md section 7: "Compose a room from independently updated canvases ... Avoid
repainting static artwork on every blink."

PSCat canvases (`lib/canvas.ps`) are a tree that paints and hit-tests itself on every
redraw. They are not retained: no canvas keeps its pixels between paints. This is by
design upstream (pscat `docs/guides/live-canvas.md` section 9; pscat epic #1813 item 2.5
"measure repainting, then decide on remembered canvases" is open). An avatar that blinks
would therefore repaint the room art and the board.

Options: (a) add retained canvases to PSCat (an engine change and an upstream release);
(b) keep the canvases as they are and let the host cache pixels at a coarser grain.

## Decision

Option (b). The application declares layers; the host caches each one.

- `gd-layers` is an array of layer names, back to front. Initial layers:
  `/room` (static room and furniture), `/board` (board, pieces, dice), `/actors`
  (avatars), `/ui` (controls, text, overlays).
- The host keeps one pixel buffer per layer. `gd-paint` paints the layer named by
  `gd-layer` on a transparent page.
- The application marks a layer stale with the native operator `gd.damage`. The host
  repaints only damaged layers and composites all of them.
- All layers start damaged.

Contract: [../contracts/runtime.md](../contracts/runtime.md) section 8.

## Consequences

- No PSCat change and no upstream dependency.
- Damage is per layer, not per rectangle. A blink repaints every avatar on `/actors`, not
  the room. Finer grain (a layer per actor, or damage rectangles) is possible later
  without changing application structure, only `gd-layers`.
- The application must damage correctly. A missing `gd.damage` shows a stale picture; an
  excess one costs time. The actor runtime damages `/actors` only when the pose changed
  by more than a threshold (social contract section 3).
- Hit testing stays in PostScript (the canvas tree's `pick`), independent of layers.
- Memory: four RGBA buffers at window resolution.
- Under psanim or plain `pscat` there are no layers; `gd.damage` is a no-op stand-in and
  the whole picture is painted.
- Performance numbers (frame time per layer, one to four avatars) are **not yet
  measured**; INIT section 7 requires them on named hardware. Work item GD-17.
- For Agora: Stage keeps a compositor optional, so a Stage host may offer a single
  surface. The application then runs with one layer
  ([../architecture/AGORA-REQUIREMENTS.md](../architecture/AGORA-REQUIREMENTS.md), AG-07).

## Evidence

- [../audit/compatibility.md](../audit/compatibility.md): row "Retained or cached
  canvases: absent by design".
- Related upstream: pscat #1813 item 2.5 (not duplicated; see
  [../audit/upstream-issues.md](../audit/upstream-issues.md)).
