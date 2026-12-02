#!/usr/bin/env bash
set -e

echo "🧈 === Butter SoundCloud Installer ==="

if ! command -v cargo > /dev/null 2>&1; then
    echo "❌ Cargo/Rust не найден! Пожалуйста, установите Rust:"
    echo "   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh"
    exit 1
fi

if ! command -v ffmpeg > /dev/null 2>&1; then
    echo "⚠️ ffmpeg не найден! Он необходим для воспроизведения онлайн-потоков SoundCloud."
    echo "   Пожалуйста, установите его (например: sudo apt install ffmpeg или sudo pacman -S ffmpeg)"
fi

TEMP_DIR=""
if [ ! -f "Cargo.toml" ] || ! grep -q "butter_soundcloud" "Cargo.toml" 2>/dev/null; then
    echo "📥 Клонирование репозитория ButterSoundCloud..."
    TEMP_DIR=$(mktemp -d)
    git clone --depth 1 https://github.com/Makar986/ButterSoundCloud.git "$TEMP_DIR"
    cd "$TEMP_DIR"
fi

echo "🔨 Сборка релизной версии..."
cargo build --release

echo "📦 Копирование исполняемого файла в ~/.local/bin/..."
mkdir -p ~/.local/bin
cp target/release/butter_soundcloud ~/.local/bin/butter_soundcloud.tmp
mv -f ~/.local/bin/butter_soundcloud.tmp ~/.local/bin/butter_soundcloud
chmod +x ~/.local/bin/butter_soundcloud

echo "🖥️ Создание ярлыка меню (~/.local/share/applications/)..."
mkdir -p ~/.local/share/applications
cat << 'EOF' > ~/.local/share/applications/butter-soundcloud.desktop
[Desktop Entry]
Name=Butter SoundCloud
GenericName=SoundCloud Player
Comment=Native SoundCloud desktop client for Linux
Exec=butter_soundcloud
Icon=multimedia-audio-player
Terminal=false
Type=Application
Categories=AudioVideo;Audio;Player;
Keywords=SoundCloud;Music;Audio;Player;Streaming;
StartupNotify=true
EOF

sed -i "s|Exec=butter_soundcloud|Exec=$HOME/.local/bin/butter_soundcloud|g" ~/.local/share/applications/butter-soundcloud.desktop

if command -v update-desktop-database > /dev/null 2>&1; then
    update-desktop-database ~/.local/share/applications > /dev/null 2>&1 || true
fi

if [ -n "$TEMP_DIR" ] && [ -d "$TEMP_DIR" ]; then
    rm -rf "$TEMP_DIR"
fi

echo ""
echo "🎉 Установка успешно завершена!"
echo "👉 Приложение 'Butter SoundCloud' добавлено в ваше меню приложений."
echo "👉 Или запустите в терминале: ~/.local/bin/butter_soundcloud (или butter_soundcloud)"
