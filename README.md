<p align="center"><img src="app-icon.svg" width="96" alt="DVDino icon"></p>

<h1 align="center">DVDino</h1>

<p align="center">Free, offline, open-source DVD-Video authoring with menus — and burning to disc.<br>
<i>Безкоштовна офлайн-програма, яка робить DVD-Video з меню і записує його на диск.</i></p>

> **Status: early development (stage 3 of 7 — simple disc menu).** You can add videos,
> pick DVD-5/9, PAL/NTSC and quality, make a simple menu (title, *Play all*, a button for each video,
> a background color or your own picture, a highlight color) and get a VIDEO_TS folder, an ISO image
> or a burned disc. The full menu editor arrives in stage 4.

## What it is

DVDino turns your own videos into a DVD that plays on a regular DVD player: pick videos, design a
menu, press *Burn*. It is meant for people who keep their videos on physical media. Existing tools
are either outdated, Linux-only or paid.

- Windows first (v1), Linux in v2. macOS is not planned.
- Interface in English for now; Ukrainian, Polish and German come back before v1.
- PAL by default, NTSC on request. DVD-5 and DVD-9, plus ISO image and VIDEO_TS folder.
- Works fully offline, sends nothing anywhere, reads only the files you choose.

**What DVDino never does:** it does not remove copy protection and does not copy commercial discs.
It only makes discs from your own videos.

## How it is built

The interface is [Tauri 2](https://tauri.app) (Rust + React/TypeScript). All video and disc work is
done by proven command-line tools that ship inside the app:

| Task | Tool | License |
|---|---|---|
| Transcoding, menu animation | [FFmpeg](https://ffmpeg.org) | GPL |
| DVD structure, menu buttons | [dvdauthor + spumux](https://github.com/ldo/dvdauthor) | GPL |
| ISO image | IMAPI2FS (built into Windows) · genisoimage on Linux | — / GPL |
| Burning on Windows | IMAPI2 (built into Windows) | — |

Windows builds of dvdauthor/spumux are compiled from source in GitHub Actions
([script](scripts/build-tools-windows.sh), [patch](scripts/patches/dvdauthor-windows.patch)).
Every build also runs an end-to-end check that the bundled tools produce a real DVD image on a clean
Windows machine ([smoke test](scripts/smoke-test-tools.ps1)).

## Download

Official builds are published only on the [Releases](../../releases) page, built automatically by
GitHub Actions with build provenance attestations. Each release lists SHA-256 checksums.
Development builds are attached to each run of the [Build workflow](../../actions/workflows/build.yml).

## Honest note

DVDino is a hobby project. Its code is written with the help of AI (Claude) and tested by the author
on a real PC, DVD drive and DVD players. Support is best-effort.

## Join the herd

Experienced developers are more than welcome to participate. Help is just as valuable with:
testing on different DVD drives and players, translations, and bug reports.

## Building from source

Requirements: Node.js 22+, Rust (stable), and the
[Tauri prerequisites](https://tauri.app/start/prerequisites/) for your OS.

```bash
npm ci
npm run tauri dev      # run in development mode
npm run tauri build    # build an installer
```

During development the app looks for `ffmpeg`, `ffprobe`, `dvdauthor`, `spumux` (and `genisoimage` on Linux) in `PATH` if the
bundled `src-tauri/tools` folder is empty.

## License

DVDino is licensed under [GPL-3.0](LICENSE). Bundled third-party tools keep their own licenses —
see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). “DVD” logos are not used: the official DVD
logo is a licensed trademark.
