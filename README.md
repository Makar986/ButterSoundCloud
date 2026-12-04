# 🧈 Butter SoundCloud

Fast, lightweight, native SoundCloud client.

- 🐧 **Linux** and 🪟 **Windows**: desktop app in Rust + Iced (this folder)
- 🤖 **Android**: native Kotlin + Jetpack Compose + Media3 app (the [`android/`](android/) folder)

## ✨ Features

- ⚡ **Native GUI**: built with [Iced](https://github.com/iced-rs/iced) (GPU-accelerated, dark theme).
- 🎵 **Full Playback Engine**: seamless audio streaming powered by Rodio with seek bar, queue, volume control, repeat modes (All / One / Off) and shuffle.
- 💾 **Audio Caching & Local Import**: automatically caches streamed tracks locally for zero-latency replay, and lets you import local audio files for tracks.
- 🎤 **Synced Lyrics & AI Transcription**: automatic synced/plain lyrics via LRCLIB, manual `.lrc`/`.txt` import, and optional local transcription with `whisper.cpp`.
- 🔍 **SoundCloud Search**: instant search for tracks, artists and albums.
- 📑 **Playlists & Likes**: sync your SoundCloud playlists and liked tracks.
- 🖱️ **Context Menu**: right-click any track to open it on SoundCloud, add it to playlists/likes, import local audio, or remove it.
- ⚙️ **Persistent Settings**: saves volume, playback modes, language, proxy configuration and session credentials.
- 🌐 **Bilingual Interface**: English and Russian (Русский).
- 🛡️ **Session Auto-Sync**: automatically picks up browser sessions and cookies (Firefox, Floorp, LibreWolf, Zen, Chrome, Chromium, Brave).
- 🔒 **Proxy Support**: built-in SOCKS5 proxy support.

---

## 🐧 Installation on Linux

### ⚡ 1-Line Quick Install
Run this in your terminal. It builds the app, installs the binary to `~/.local/bin/` and adds a launcher to your application menu:

```bash
curl -sSL https://raw.githubusercontent.com/Makar986/ButterSoundCloud/main/install.sh | bash
```

### 🛠️ Manual Installation

#### 1. Requirements
Install Rust, `ffmpeg` (needed for SoundCloud audio streams) and the ALSA development headers:
- **Arch / Manjaro**: `sudo pacman -S rust alsa-lib ffmpeg`
- **Ubuntu / Debian**: `sudo apt install cargo libasound2-dev pkg-config ffmpeg`
- **Fedora**: `sudo dnf install cargo alsa-lib-devel ffmpeg`

#### 2. Clone & Install
```bash
git clone https://github.com/Makar986/ButterSoundCloud.git
cd ButterSoundCloud
./install.sh
```

Or build it yourself:
```bash
cargo build --release
./target/release/butter_soundcloud
```

### 🗑️ Uninstallation
```bash
rm -f ~/.local/bin/butter_soundcloud
rm -f ~/.local/share/applications/butter-soundcloud.desktop
```

---

## 🪟 Installation on Windows

Works on Windows 10 (1809+) and Windows 11. All commands below go into **PowerShell**.

### 1. Install the tools
`winget` comes with Windows 10/11 out of the box:

```powershell
# Git
winget install --id Git.Git -e
# Rust (rustup, MSVC toolchain)
winget install --id Rustlang.Rustup -e
# C++ build tools: Rust needs them for linking and for compiling bundled SQLite
winget install --id Microsoft.VisualStudio.2022.BuildTools -e --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
# ffmpeg: required for HLS streams (most SoundCloud tracks)
winget install --id Gyan.FFmpeg -e
```

> ⚠️ **Close and reopen PowerShell** after installing so the new `PATH` takes effect. Check it:
> ```powershell
> cargo --version
> ffmpeg -version
> ```
> If `cargo` isn't found, run `rustup default stable-msvc`.

<details>
<summary>No winget? Install manually</summary>

1. Git: <https://git-scm.com/download/win>
2. Rust: download and run `rustup-init.exe` from <https://rustup.rs>. It will offer to install Visual Studio Build Tools (the "Desktop development with C++" workload); accept.
3. ffmpeg: download the "release essentials" build from <https://www.gyan.dev/ffmpeg/builds/>, extract it to `C:\ffmpeg`, and add `C:\ffmpeg\bin` to `PATH`
   (Start → "Edit the system environment variables" → Environment Variables → `Path` → New).
</details>

### 2. Build
```powershell
git clone https://github.com/Makar986/ButterSoundCloud.git
cd ButterSoundCloud
cargo build --release
```
The first build takes 5–15 minutes. The result is `target\release\butter_soundcloud.exe`.

### 3. Install and create a Start menu shortcut
```powershell
$dir = "$env:LOCALAPPDATA\Programs\ButterSoundCloud"
New-Item -ItemType Directory -Force $dir | Out-Null
Copy-Item .\target\release\butter_soundcloud.exe $dir -Force

$lnk = (New-Object -ComObject WScript.Shell).CreateShortcut("$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Butter SoundCloud.lnk")
$lnk.TargetPath = "$dir\butter_soundcloud.exe"
$lnk.WorkingDirectory = $dir
$lnk.Save()
```
After this, **Butter SoundCloud** shows up in the Start menu. The release build runs without a console window.

### 4. Signing in to SoundCloud on Windows
- **Firefox, LibreWolf, Floorp, Zen, Waterfox**: the session is picked up automatically. Just sign in to soundcloud.com in the browser, then press the session sync button in the app settings.
- **Chrome / Edge / Brave / Opera**: on Windows these browsers encrypt cookies (DPAPI / App-Bound Encryption), so they can't be read automatically. Paste the token manually instead:
  1. Open soundcloud.com in the browser while signed in → `F12` → **Application** → **Cookies** → `https://soundcloud.com`.
  2. Copy the value of the `oauth_token` cookie (looks like `2-123456-…`).
  3. In Butter SoundCloud: **Settings → OAuth token** → paste → **Save**.

### 5. Where data is stored
| Data | Path |
|---|---|
| Settings, lyrics | `%APPDATA%\butter_soundcloud\` |
| Track cache | `%LOCALAPPDATA%\butter_soundcloud\cache\` |
| Imported tracks, whisper | `%LOCALAPPDATA%\butter_soundcloud\` |

**AI lyrics (optional)**: put `whisper-cli.exe` (from the [whisper.cpp releases](https://github.com/ggml-org/whisper.cpp/releases), together with its DLLs) and the `ggml-tiny.bin` model into `%LOCALAPPDATA%\butter_soundcloud\whisper\`.

### 🗑️ Uninstallation on Windows
```powershell
Remove-Item -Recurse -Force "$env:LOCALAPPDATA\Programs\ButterSoundCloud", "$env:LOCALAPPDATA\butter_soundcloud", "$env:APPDATA\butter_soundcloud"
Remove-Item "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Butter SoundCloud.lnk"
```

<details>
<summary>Building the .exe from Linux (cross-compilation)</summary>

```bash
# Arch: sudo pacman -S mingw-w64-gcc   |   Ubuntu: sudo apt install gcc-mingw-w64-x86-64
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu
# → target/x86_64-pc-windows-gnu/release/butter_soundcloud.exe (only needs system DLLs)
```
</details>

---

## 🤖 Android

The Android version is a standalone native app in [`android/`](android/). Iced has no production-ready Android support, so the UI was rewritten in Jetpack Compose. The SoundCloud logic (client_id, search, likes, playlists, stream resolving, LRCLIB) was ported from `src/` to Kotlin.

### What the mobile version adds
- Bottom navigation (Search / Playlists / Likes / Profile / Settings), a mini player above it, and a full-screen player with **Now playing / Lyrics / Queue** tabs.
- **Background playback** through Media3 `MediaSession`: notification, lock screen, headset buttons, Bluetooth.
- ExoPlayer plays HLS itself, so **no ffmpeg is needed**.
- Audio cache (512 MB, LRU): fully cached mp3 tracks play without a network connection.
- Long-press a track for its menu: play next, add to queue, like, open on SoundCloud, share.
- Pull-to-refresh, filtering and sorting of likes.
- Synced lyrics from LRCLIB that auto-scroll with the track and seek when you tap a line, plus variant switching, manual search and `.lrc`/`.txt` import.

### 🔐 Sign-in: compromises
On the desktop, the app reads SoundCloud cookies straight from browser profiles. On Android that's impossible, because each app's data is isolated. So there are three options:

| Option | What works | Limitations |
|---|---|---|
| **Sign in through the built-in browser** (WebView, soundcloud.com/signin) | Everything, including likes | Google blocks "Sign in with Google" inside embedded browsers. Workaround: set a password for your account on soundcloud.com (Settings → Account → password reset), then sign in with email + password |
| **Paste an OAuth token** (from desktop Butter SoundCloud or the browser's `oauth_token` cookie) | Likes, playlists, profile, Go+ | No DataDome cookies, so liking may run into the captcha. Fix: **Settings → Refresh session** |
| **Public profile without signing in** (profile link / username / ID) | Search, playback, likes and playlists of a public profile | You can't like tracks or see private playlists |

Why not "proper" OAuth: the official SoundCloud OAuth requires a registered (moderated) app and grants access to the public `api.soundcloud.com`. This client, like the desktop one, works with the web version's internal `api-v2`. The token is stored in the app's private storage (`allowBackup=false`).

### What wasn't ported, and why
- **Whisper / AI lyrics**: too heavy for a phone (model size and CPU time). LRCLIB and file import are still there.
- **Importing local audio in place of a track**: removed for now. Downloaded tracks end up in the cache automatically.
- **Volume slider**: Android uses the system volume (hardware buttons).
- **Language switcher**: the app follows the system language (Russian / English).
- **Proxy for the sign-in browser**: the proxy applies to the API and audio, but not to the WebView.

### Building the APK
You need the Android SDK (platform 35) and JDK 17 or 21.

```bash
cd android
echo "sdk.dir=$HOME/Android/Sdk" > local.properties   # path to your SDK
./gradlew assembleRelease                             # JDK 17/21 in JAVA_HOME
# → app/build/outputs/apk/release/app-release.apk
adb install app/build/outputs/apk/release/app-release.apk
```
On Windows: `gradlew.bat assembleRelease`, and in `local.properties` use `sdk.dir=C\:\\Users\\<you>\\AppData\\Local\\Android\\Sdk`.
You can also just open the `android/` folder in Android Studio and press ▶.

> The release APK is signed with the debug key so it installs right away. For publishing, set up your own `signingConfig`.

Requirements: Android 8.0+ (API 26).

---

## 📦 License
GNU General Public License v3.0 (GPL-3.0). See [LICENSE](LICENSE) for details.

---
> ⚡ *Everything here is 100% pure vibecoding.*
