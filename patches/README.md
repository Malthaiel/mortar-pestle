# Edited copies of other people's libraries

Each folder here is a library by someone else, at one exact release, with a few lines changed by us. The root `Cargo.toml` `[patch.crates-io]` table points the build at them, and its comments say why each edit exists and whether the maker's next release ends it.

These folders are **not** under this repo's licence. Each stays under its maker's own terms; the licence text sits in the folder.

| Folder | Release | Maker | Licence | Our edit (`<name>.diff`) |
|---|---|---|---|---|
| `softbuffer` | 0.4.8 | [rust-windowing/softbuffer](https://github.com/rust-windowing/softbuffer) | MIT OR Apache-2.0 | see-through Wayland surfaces; a surface that shrinks to half its buffer memory or less gets its buffers afresh, handing the big ones back (the pool only grew): 1 file, 14 changed lines |
| `iced_tiny_skia` | 0.14.1 | [iced-rs/iced](https://github.com/iced-rs/iced) | MIT | fourteen fixes to the CPU painter (the ninth: a line one pixel thin lands on a whole row; the tenth: a plain box's left and right sides on whole pixels, so two boxes meeting leave no dark line, both 2026-11-23; the eleventh: niri is told what changed since the picture it shows, not since the one in the buffer at hand, which left a menu row's hover light on screen, `compositor::changes`, 2026-12-01; the twelfth: a text's own clip cuts its letters, `draw_cached`, 2026-12-05; the thirteenth: a moved stroke repaints its whole width, not just its path, which left the outer half of a thick moving line as a trail, `Primitive::visible_bounds`, 2026-12-08; the fourteenth: a letter's edge greys corrected as Skia's `SkMaskGamma` does, `text.rs` `edge`, 2026-12-11), plus three pieces of our own (sheets: parts painted on niri subsurfaces of their own that niri places and stretches, `src/sheet.rs`, in place of the stretch for Caelestia's jelly, deleted 2026-11-29 in `75f41ce`; dot-by-dot pictures; a see-through box's shadow laid flat inside, for Material's two shadows, 2026-11-30): 9 files, 2,686 changed lines (`git apply --numstat`, the LICENSE note left out; counted again 2026-12-11) |
| `exwlshellev` | 0.21.2 | [waycrate/exwlshelleventloop](https://github.com/waycrate/exwlshelleventloop) | MIT | a layer surface's size change and input region travel with its next frame: 2 files, 142 changed lines; a normal window takes the size niri gives it (the maker's 0.21.4 fix): 1 file, 9 changed lines |
| `iced_core` | 0.14.0 | [iced-rs/iced](https://github.com/iced-rs/iced) | MIT | a font's letter spacing (`Font::letter_spacing`, Material's tracking): 1 file, 19 changed lines |
| `iced_graphics` | 0.14.0 | [iced-rs/iced](https://github.com/iced-rs/iced) | MIT | that spacing handed to cosmic-text in ems (`to_attributes`): 4 files, 41 changed lines; a hit's byte counted in the whole text, not its line only (`hit_test`, Notes' selecting, 2026-12-05): 1 file, 16 changed lines; the apps' font, Apple's static SF Pro, drawn as a Mac draws it (Apple Look chat 26, 2026-12-11): SF Pro Text swapped for SF Pro Display from 20 px, and the drawn face's own tracking for the size (its `trak` table, copied in, test-checked against the files) where a text sets no spacing of its own; every font its own weights and slanted faces (Lexend's tilt, Onest's Apple-matched weights and the Mac's thickening of small words before, in git): `src/text.rs`, 103 changed lines in all |
| `cosmic-text` | 0.15.0 | [pop-os/cosmic-text](https://github.com/pop-os/cosmic-text) | MIT OR Apache-2.0 | the basic shaper at the font's real weight (Rubik's default is Light); the weight set as normalized coords, outlines too; 0.19's variable weight match carried back: 5 files, 90 changed lines |
| `iced_widget` | 0.14.2 | [iced-rs/iced](https://github.com/iced-rs/iced) | MIT | the typing cursor in a colour of its own and 2 wide (Material's caret): 2 files, 19 changed lines; a stale `use std::f32` dropped so the copy builds without a warning: 1 file, 1 line; the rich text tells the byte under a press and a held drag (`Rich::on_point`, Notes' selecting, 2026-12-05): 1 file, 76 changed lines |
| `iced_term` | 0.8.0 | [Harzu/iced_term](https://github.com/Harzu/iced_term) | MIT | iced without its default features (wgpu, x11 and theme detection stayed out of every app) and tokio's `sync` only, not `full`: 1 file, 3 changed lines (M&P Terminal step 1, 2026-12-11); Zed's terminal look (his pick 2026-12-11, numbers read from Zed 1.32.0, no code copied): a cell's width of room on the left, the rows' spare height over them once text reaches the bottom, the line height rounded not cut, letters from their cell's top-left, the cursor's shapes (hollow without the keys) drawn apart every picture, picked words on Zed's rounded selection shape in their own colours, 1-thick underline and strike-through where gpui puts them, a see-through ground (`#rrggbbaa`) only where a cell has it: 5 files, 419 changed lines (`git apply --numstat`) |
| `iced_exwlshell` | 0.21.2 | [waycrate/exwlshelleventloop](https://github.com/waycrate/exwlshelleventloop) | MIT | the mouse's back and forward buttons (1 file, 8 changed lines); a normal window's name from its first frame (1 file, 8 changed lines); an input region handed whole to exwlshellev to travel with the next frame (2 files, 17 changed lines) + two exact pins in its `Cargo.toml` |

## The diff files

`<name>.diff` is exactly what we changed against the maker's release (plus the licence text where the published package carries none). Read it instead of hunting through the folder.

## Making a copy again

```sh
patches/remake.sh <name> <version>          # the maker's release + <name>.diff -> patches/<name>
patches/remake.sh --diff <name> <version>   # write <name>.diff again from patches/<name>
```

Moving a copy to a newer release: run the first line with the new version, mend whatever part of the diff no longer fits, build, then run the second line. Leave out every fix the root `Cargo.toml` marks GOES once its release is the base. Files no app builds (`examples/`, `benches/`, `tests/`, the makers' lock files, a README the library does not read at build time) are left out of the copies.

## The exwlshell family is pinned

The two exwlshell copies are release 0.21.2, and the maker's other packages of that release must stay there with them. Four exact pins (`=0.21.2`) hold them: `iced_exwlshell` and `iced_wayland_subscriber` in `apps/shell/Cargo.toml`, `iced_exwlshell_macros` and `iced_exdevtools` in `patches/iced_exwlshell/Cargo.toml`. Without them a `cargo update` takes the 0.21.4 ones and the build stops (tried 2026-11-10: with all four in, a full `cargo update` builds). Lift all four only together with a re-make of both copies.
