# 🧈 Butter SoundCloud (Linux)

Fast, lightweight, native SoundCloud desktop client for Linux built with Rust and Iced.

## ✨ Features

- ⚡ **Native Linux GUI**: Built using [Iced](https://github.com/iced-rs/iced) (GPU-accelerated, dark theme).
- 🎵 **Full Playback Engine**: Seamless audio streaming powered by Rodio with seek bar, queue, volume control, repeat modes (All / One / Off), and shuffle.
- 💾 **Audio Caching**: Automatically caches streamed tracks locally for zero-latency instant replay.
- 🔍 **SoundCloud Search**: Instant search for tracks, artists, and albums.
- 📑 **Playlists & Likes**: Sync your SoundCloud playlists and liked tracks.
- 🖱️ **Context Menu**: Right-click on any track to open on SoundCloud, add to playlists/likes, or remove.
- 🌐 **Bilingual Interface**: Support for English and Russian (Русский).
- 🛡️ **Session Auto-Sync**: Automatic extraction of browser sessions and cookies (Firefox, Floorp, LibreWolf, Zen, Chrome, Chromium, Brave).
- 🔒 **Proxy Support**: Built-in SOCKS5 proxy support.

## 🚀 Installation & Running

### Option 1: Automatic Install (Recommended)
This compiles the release binary and adds it to your application menu:
```bash
./install.sh
```

### Option 2: Cargo Install
```bash
cargo install --path .
```

### Option 3: Manual Build
```bash
cargo build --release
./target/release/butter_soundcloud
```

## 📦 License
GNU General Public License v3.0 (GPL-3.0) — see [LICENSE](LICENSE) for details.

---
> ⚡ *Everything here is 100% pure vibecoding.*
