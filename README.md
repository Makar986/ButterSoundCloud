# 🧈 Butter SoundCloud (Linux)

Fast, lightweight, native SoundCloud desktop client for Linux built with Rust and Iced.

## ✨ Features

- ⚡ **Native Linux GUI**: Built using [Iced](https://github.com/iced-rs/iced) (GPU-accelerated, dark theme).
- 🎵 **Full Playback Engine**: Seamless audio streaming powered by Rodio with seek bar, queue, volume control, repeat modes (All / One / Off), and shuffle.
- 💾 **Audio Caching & Local Import**: Automatically caches streamed tracks locally for zero-latency replay, plus supports importing local audio files for tracks.
- 🎤 **Synced Lyrics & AI Transcription**: Automatic synced/plain lyrics via LRCLIB, manual `.lrc`/`.txt` import, and optional local transcription with `whisper.cpp`.
- 🔍 **SoundCloud Search**: Instant search for tracks, artists, and albums.
- 📑 **Playlists & Likes**: Sync your SoundCloud playlists and liked tracks.
- 🖱️ **Context Menu**: Right-click on any track to open on SoundCloud, add to playlists/likes, import local audio, or remove.
- ⚙️ **Persistent Settings**: Automatically saves volume, playback modes, language, proxy configuration, and session credentials.
- 🌐 **Bilingual Interface**: Support for English and Russian (Русский).
- 🛡️ **Session Auto-Sync**: Automatic extraction of browser sessions and cookies (Firefox, Floorp, LibreWolf, Zen, Chrome, Chromium, Brave).
- 🔒 **Proxy Support**: Built-in SOCKS5 proxy support.

---

## 🚀 Installation

### ⚡ 1-Line Quick Install
Run this in your terminal to automatically build, install the binary to `~/.local/bin/`, and create the desktop launcher in your application menu:

```bash
curl -sSL https://raw.githubusercontent.com/Makar986/ButterSoundCloud/main/install.sh | bash
```

---

### 🛠️ Manual Installation

#### 1. Requirements
Make sure you have Rust, `ffmpeg` (required for SoundCloud audio streams), and ALSA development headers installed:
- **Arch / Manjaro**: `sudo pacman -S rust alsa-lib ffmpeg`
- **Ubuntu / Debian**: `sudo apt install cargo libasound2-dev pkg-config ffmpeg`
- **Fedora**: `sudo dnf install cargo alsa-lib-devel ffmpeg`

#### 2. Clone & Install
```bash
git clone https://github.com/Makar986/ButterSoundCloud.git
cd ButterSoundCloud
./install.sh
```

Or build manually:
```bash
cargo build --release
./target/release/butter_soundcloud
```

---

### 🗑️ Uninstallation
To completely remove the app from your system:
```bash
rm -f ~/.local/bin/butter_soundcloud
rm -f ~/.local/share/applications/butter-soundcloud.desktop
```

---

## 📦 License
GNU General Public License v3.0 (GPL-3.0) — see [LICENSE](LICENSE) for details.

---
> ⚡ *Everything here is 100% pure vibecoding.*
