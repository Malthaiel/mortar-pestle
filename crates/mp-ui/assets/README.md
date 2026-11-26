Font: Rubik (variable, weights 300-900 in one file), SIL Open Font License 1.1, see OFL.txt; googlefonts/rubik, Version 2.300. Shared by every native app (mp-shell, mp-files, mp-settings). His pick for the Search Look (2026-11-20), the font every app had before the Noctalia Look; Inter (the Search website's) is a note to try later. iced copies each loaded font into the heap (`iced_graphics` 0.14 `text.rs` `load_font`, `into_owned`), so every app carries this 352 KB file once.

Its digits are not one width (a 1 398 units, an 8 618): `music/seek.rs` reads the widest.

Ioskeley Mono (Noctalia Look, 2026-11-08 to 2026-11-20) is in git history before the Search Look step 1 commit.

Pictures (Keybinds plan step 2, 2026-11-21): bx-search.svg, the search field's glass (`search::glass`), copied from `apps/shell/assets` (Boxicons v3 Filled, https://docs.boxicons.com/free) as the field moved here; the shell's copies go when the music box moves over to `mp_ui::search`.

Page fonts (`mp_ui::page::FONTS`; Notes' until Voice Notes step 4, 2026-11-26, when the left panel's Notes tab drew the page too): RubikItalic.ttf: Rubik's own italic (googlefonts/rubik `Rubik-Italic[wght].ttf`, the same release as mp-ui's Rubik.ttf, SIL Open Font License 1.1, see OFL.txt), trimmed with pyftsubset to U+0000-024F, 0300-036F, 2000-206F, 20A0-20CF, 2100-214F, 2190-21FF (355 KB to 111 KB; iced copies each font into the heap), his pick 2026-11-22. The page's code: Noto Sans Mono Regular, not carried: dots' `install.sh` links the system file into `~/.config/mp-shell/fonts/`.

Picture font (Notes Icons plan step 1, 2026-11-23): `boxicons/boxicons-filled.ttf` (`page::icons`), the makers' filled Boxicons font from `@boxicons/core` 1.0.6 (npm, MIT, `boxicons/LICENSE`), remade by `boxicons/make.py` (Rubik's units, each picture's middle at half Rubik's x-height, Rubik's line measures, its stale glyph boxes counted again; 300 KB to 245 KB); `boxicons/names` the 1,884 names in letter order (U+F101 on). Every `:name:` picture typed in a page and the arrow after web links (`arrow-out-up-right-square`, Obsidian's `external-link.svg`'s nearest) are its letters.
