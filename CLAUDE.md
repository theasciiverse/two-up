# Two-up

Our own small game for Asciiverse (id `two-up`, kind `game`), first version
2026-12-31. Rust, Crossterm only. Local repo, no remote yet.

- `game.rs` rules, `app.rs` flow, keys and text on screen, `scene.rs` picture,
  `paint.rs` canvas to cells, `sound.rs` clips made from sines, `texts.rs`.
  `term.rs` and `alsa.rs` come from second-reality.
- Decisions: matchsticks, never money or a shop (two-up is for adults in
  Australia, and the catalog is for families); fair pennies, and the throw's
  marker only decides whether a throw is valid, never how the pennies fall;
  history on screen only from the sources in README.md; no drink in the
  pictures or the talk; Behind the Lines is a quiet rest camp, no fighting.
- Checks: `cargo test`, `python3 tools/try.py` (a minute), `tools/shots.sh
  80x24` and look at the pictures. Builds need `TMPDIR` on disk on rover.
- `--still 100x30 KEYS` prints one picture: `_` is Space, `<` `>` arrows, a
  digit waits that many half seconds.
- Open: David's play-through, preview cast, release workflow (Linux builds on
  glibc, not musl, or there is no sound), who goes public and when.
