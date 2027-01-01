#!/usr/bin/env bash
# Build in the development container; run the native window on the desktop.
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
project_dir=$PWD
mode=${1:-preview}
container=ubuntu-24-dev
output_dir=/tmp/peligames-gpui-check
preview_pid=

usage() {
    echo "Uso: $0 [preview|watch|build|run]"
    echo "  preview  Compila com 8 tarefas e abre a janela (padrão)."
    echo "  watch    Recompila e reabre ao salvar alterações, menos com um jogo aberto; Ctrl+C encerra."
    echo "  build    Somente compila no contêiner ubuntu-24-dev."
    echo "  run      Abre a última compilação, sem recompilar."
}
case "$mode" in preview|watch|build|run) ;; -h|--help) usage; exit 0 ;; *) usage >&2; exit 2 ;; esac

stop_preview() {
    if [[ -n "$preview_pid" ]]; then
        if kill -0 "$preview_pid" 2>/dev/null; then
            kill "$preview_pid" 2>/dev/null || true
        fi
        wait "$preview_pid" 2>/dev/null || true
        preview_pid=
    fi
}
cleanup() { stop_preview; }
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

# Serialize builds and watched previews, without terminating unrelated windows.
if [[ "$mode" != run ]]; then
    command -v podman >/dev/null || { echo "Podman não encontrado." >&2; exit 1; }
    command -v flock >/dev/null || { echo "flock não encontrado." >&2; exit 1; }
    mkdir -p -- "$output_dir"
    exec 9>"$output_dir/preview.lock"
    flock -n 9 || { echo "Outra prévia/compilação está usando este script." >&2; exit 1; }
    [[ $(podman inspect --format '{{.State.Running}}' "$container" 2>/dev/null) == true ]] || {
        echo "Inicie o contêiner de desenvolvimento: podman start $container" >&2
        exit 1
    }
fi
build() {
    echo "Compilando GPUI no $container · 8 tarefas · temporários em /tmp…"
    podman exec --user "$(id -u):$(id -g)" --env CARGO_INCREMENTAL=1 --workdir "$project_dir" "$container" \
        sh ./scripts/experimento-gpui.sh build 9>&-
}
start_preview() {
    local binary="$output_dir/debug/peligames-native"
    [[ -x "$binary" ]] || {
        echo "Executável não encontrado em $binary. Execute $0 build." >&2
        return 1
    }
    echo "Abrindo GPUI com o perfil padrão em ~/.config/PeliGames."
    # What the launcher leaves running, as the monitor of a game, must not keep the lock.
    "$binary" 9>&- &
    preview_pid=$!
}
binary_snapshot() {
    # Cargo replaces the executable only after a successful link. Metadata avoids
    # hashing a large binary every two seconds and notices external builds too.
    stat -c '%i:%s:%y' "$output_dir/debug/peligames-native" 2>/dev/null || true
}
snapshot() {
    # Stat metadata catches normal writes and atomic editor saves without
    # rereading all sources and image assets on every poll.
    find native -type d -name target -prune -o -type f \
        \( -name '*.rs' -o -name '*.toml' -o -name '*.lock' -o -name '*.wgsl' \
        -o -name '*.hlsl' -o -name '*.metal' \
        -o -name '*.svg' -o -name '*.png' -o -name '*.jpg' \) \
        -printf '%p\0%i:%s:%T@:%C@\0' |
        sort -z | sha256sum
}
playing() {
    # The monitor of a session of the launcher, or any game in Proton or Wine.
    pgrep -f -- '--monitor-game' >/dev/null || pgrep -x wineserver >/dev/null
}
case "$mode" in
    build) build ;;
    run) start_preview; wait "$preview_pid" ;;
    preview) build; start_preview; wait "$preview_pid" ;;
    watch)
        echo "Observando native/. Salve para recompilar. Ctrl+C encerra esta prévia."
        previous=$(snapshot)
        if build; then start_preview; else echo "Build falhou; aguardando a próxima alteração." >&2; fi
        previous_binary=$(binary_snapshot)
        waiting=
        while sleep 0.5; do
            # A build makes the game stutter, and reopening the window closes the full screen.
            if playing; then
                [[ -n "$waiting" ]] || echo "Jogo aberto: a prévia só recompila e reabre quando ele fechar."
                waiting=1
                sleep 2
                continue
            fi
            waiting=
            current_binary=$(binary_snapshot)
            if [[ -n "$current_binary" && "$current_binary" != "$previous_binary" ]]; then
                echo "Compilação externa detectada; reabrindo a prévia…"
                stop_preview
                start_preview
                previous_binary=$current_binary
            fi
            current=$(snapshot)
            [[ "$current" != "$previous" ]] || continue
            # Debounce bursts of editor writes without a fixed one-second delay.
            while :; do
                sleep 0.5
                settled=$(snapshot)
                [[ "$settled" == "$current" ]] && break
                current=$settled
            done
            previous=$current
            if build; then
                stop_preview
                start_preview
                previous_binary=$(binary_snapshot)
            else
                echo "Build falhou. A janela anterior foi preservada; corrija e salve." >&2
            fi
        done
        ;;
esac
