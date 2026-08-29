#!/usr/bin/env bash
set -e

echo "🔨 Сборка релизной версии Butter SoundCloud..."
cargo build --release

echo "📦 Копирование исполняемого файла в ~/.local/bin/..."
mkdir -p ~/.local/bin
cp target/release/butter_soundcloud ~/.local/bin/butter_soundcloud
chmod +x ~/.local/bin/butter_soundcloud

echo "🖥️ Установка ярлыка в меню приложений (~/.local/share/applications/)..."
mkdir -p ~/.local/share/applications
cp butter-soundcloud.desktop ~/.local/share/applications/butter-soundcloud.desktop
sed -i "s|Exec=butter_soundcloud|Exec=$HOME/.local/bin/butter_soundcloud|g" ~/.local/share/applications/butter-soundcloud.desktop

if command -v update-desktop-database > /dev/null 2>&1; then
    update-desktop-database ~/.local/share/applications > /dev/null 2>&1 || true
fi

echo "✔ Установка завершена! Приложение 'Butter SoundCloud' доступно в меню приложений и по команде 'butter_soundcloud'."
