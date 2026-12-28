#!/usr/bin/env bash
# Tellal'ı kaldırır. Yapılan videolara ve indirilen modellere dokunmaz.
set -euo pipefail

# İletileri sistem dilinde yazar: ileti "Türkçe" "English"
ileti() {
    case "${LANGUAGE:-${LC_ALL:-${LC_MESSAGES:-${LANG:-}}}}" in
    tr | tr_* | tr:*) echo "$1" ;;
    *) echo "$2" ;;
    esac
}

veri="${XDG_DATA_HOME:-$HOME/.local/share}"
rm -f "$HOME/.local/bin/tellal" \
    "$veri/applications/io.tellal.Tellal.desktop" \
    "$veri/icons/hicolor/scalable/apps/io.tellal.Tellal.svg"

ileti "Kaldırıldı. Videoların duruyor. İndirilen modeller $veri/tellal içinde." \
    "Removed. Your videos are kept. Downloaded models are in $veri/tellal."
