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

## 🚀 Building & Running

### Requirements
- Rust (2024 edition or latest stable)
- ALSA development libraries (`libasound2-dev` on Debian/Ubuntu, `alsa-lib-devel` on Fedora/RHEL, `alsa-lib` on Arch)

### Run
```bash
cargo run --release
```

## 📦 License
GNU General Public License v3.0 (GPL-3.0) — see [LICENSE](LICENSE) for details.

---
> ⚡ *Everything here is 100% pure vibecoding.*
