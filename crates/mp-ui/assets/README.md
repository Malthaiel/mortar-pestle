Font: Rubik (variable, weights 300-900 in one file), SIL Open Font License 1.1, see OFL.txt; googlefonts/rubik, Version 2.300. Shared by every native app (mp-shell, mp-files, mp-settings). His pick for the Search Look (2026-11-20), the font every app had before the Noctalia Look; Inter (the Search website's) is a note to try later. iced copies each loaded font into the heap (`iced_graphics` 0.14 `text.rs` `load_font`, `into_owned`), so every app carries this 352 KB file once.

Its digits are not one width (a 1 398 units, an 8 618): `music/seek.rs` reads the widest.

Ioskeley Mono (Noctalia Look, 2026-11-08 to 2026-11-20) is in git history before the Search Look step 1 commit.

Pictures (Keybinds plan step 2, 2026-11-21): bx-search.svg / tb-search.svg, the search field's glass (`search::glass`), copied from `apps/shell/assets` (Boxicons v3 Filled, https://docs.boxicons.com/free; Tabler Icons 3.51.0 outline, MIT) as the field moved here; the shell's copies go when the music box moves over to `mp_ui::search`.
