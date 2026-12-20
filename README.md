# rustube

A tiny ad-free video search and play app for PC, written in Rust.

It never opens a web page. Search uses `yt-dlp` (metadata only) and playback uses `mpv`, so there are no ads, no tracking scripts and no browser engine. The app itself idles at a few tens of MB.

## 1. Install the helpers

**Windows 10/11** (in PowerShell):

    winget install yt-dlp.yt-dlp
    winget install shinchiro.mpv

**Linux (CachyOS / Arch):**

    sudo pacman -S yt-dlp mpv

Close and reopen your terminal so `yt-dlp` and `mpv` are on PATH.

## 2. Install Rust

Get it from https://rustup.rs (on Windows it also asks for the Visual Studio C++ Build Tools; accept that).

## 3. Build and run

    cd rustube
    cargo run --release

The first build takes a few minutes. The finished program is `target/release/rustube` (`rustube.exe` on Windows); copy it anywhere and double-click it.

## Using it

- Type a search and press Enter, then click a result to play it in mpv.
- Paste a video link and press Enter to play it directly.
- Pick a quality first. 360p or Audio only uses the least data and memory.
- In mpv: Space = pause, arrow keys = seek, `f` = fullscreen, `q` = quit.

## If search stops working

YouTube changes often. Update the helper: `yt-dlp -U` (or `winget upgrade yt-dlp.yt-dlp`).
