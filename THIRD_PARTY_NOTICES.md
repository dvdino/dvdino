# Third-party software

DVDino ships the following programs unchanged (except where noted) in its `tools` folder.
Their license texts are included in `tools/licenses` of every build; exact versions and sources
are listed in `tools/BUILD-INFO.txt`.

| Program | Authors | License | Source |
|---|---|---|---|
| FFmpeg, FFprobe | FFmpeg developers | GPL (static GPL build by BtbN/FFmpeg-Builds) | https://ffmpeg.org · https://github.com/BtbN/FFmpeg-Builds |
| dvdauthor, spumux | Scott Smith, Lawrence D'Oliveiro and contributors | GPL-2.0-or-later | https://github.com/ldo/dvdauthor — built with a small Windows patch: `scripts/patches/dvdauthor-windows.patch` |
| MSYS2 runtime and libraries | MSYS2 / Cygwin projects and others | various open-source licenses | https://www.msys2.org |

Fonts bundled in the interface: Manrope and JetBrains Mono — SIL Open Font License 1.1.
The disc menu is drawn with fonts built into the program (`src-tauri/menu/fonts`, license texts next
to the fonts, files unchanged except Manrope, which is merged from its Latin and Cyrillic parts):
Manrope Bold and ExtraBold (SIL Open Font License 1.1), Inter Bold (SIL Open Font License 1.1),
Liberation Serif Bold (SIL Open Font License 1.1) and DejaVu Sans Mono Bold (Bitstream Vera license,
DejaVu changes in the public domain). Drawing uses the Rust libraries tiny-skia (BSD-3-Clause) and
ab_glyph (Apache-2.0).

The patents on MPEG-2 video (last US patent expired 13 Feb 2018) and AC-3 audio (20 Mar 2017)
have expired.
