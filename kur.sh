#!/usr/bin/env bash
# Tellal'ı yalnızca bu kullanıcı için kurar. Yeniden çalıştırmak güvenlidir.
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")"

# İletileri sistem dilinde yazar: ileti "Türkçe" "English"
ileti() {
    case "${LANGUAGE:-${LC_ALL:-${LC_MESSAGES:-${LANG:-}}}}" in
    tr | tr_* | tr:*) echo "$1" ;;
    *) echo "$2" ;;
    esac
}

program="$HOME/.local/bin/tellal"
veri="${XDG_DATA_HOME:-$HOME/.local/share}"

if ! command -v ffmpeg >/dev/null || ! command -v ffprobe >/dev/null; then
    ileti "Önce ffmpeg gerekli: sudo apt install ffmpeg" "ffmpeg is required first: sudo apt install ffmpeg"
    exit 1
fi

surum="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)"
# Hazır paketten kurulurken derleme yapılmaz.
if [ -x hazir/tellal ]; then
    kaynak=hazir/tellal
else
    ileti "Derleniyor…" "Building…"
    cargo build --release --locked
    kaynak=target/release/tellal
fi

install -D -m 755 "$kaynak" "$program"
install -D -m 644 simge/io.tellal.Tellal.svg "$veri/icons/hicolor/scalable/apps/io.tellal.Tellal.svg"
# Masaüstü, klasörün tarihi değişince ikonları yeniden okur.
touch "$veri/icons/hicolor"

mkdir -p "$veri/applications"
cat >"$veri/applications/io.tellal.Tellal.desktop" <<MASAUSTU
[Desktop Entry]
Type=Application
Name=Tellal
GenericName=Lyric Video Maker
GenericName[tr]=Şarkı Sözü Videosu Yapıcı
Comment=Turn a song and its lyrics into a 3D lyric video
Comment[tr]=Şarkıyı ve sözlerini 3B sözlü videoya çevir
Exec="$program" %F
Icon=io.tellal.Tellal
Categories=AudioVideo;GTK;
Keywords=lyrics;video;music;song;
Keywords[tr]=söz;video;müzik;şarkı;klip;
StartupWMClass=io.tellal.Tellal
X-Farika-Version=$surum
MASAUSTU

ileti "Kuruldu. Uygulama menüsünden Tellal'ı aç." "Installed. Open Tellal from the app menu."
if pgrep -u "$UID" -x tellal >/dev/null; then
    ileti "Açık olan Tellal eski sürüm; kapatıp yeniden aç." "The running Tellal is the old version; close and reopen it."
fi
