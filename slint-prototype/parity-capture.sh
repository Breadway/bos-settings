#!/usr/bin/env bash
# Capture both real binaries at native window sizes on a private compositor.
set -euo pipefail

if [[ ${1:-} != --sandbox ]]; then
    if (( $# < 3 )); then
        echo "Usage: $0 SVELTE_BINARY SLINT_BINARY NEW_OUTPUT_DIR [VIEW ...]" >&2
        exit 2
    fi
    script=$(realpath "$0")
    svelte=$(realpath "$1")
    slint=$(realpath "$2")
    mkdir -- "$3"
    output=$(realpath "$3")
    shift 3
    sha256sum -- "$svelte" "$slint" > "$output/binaries.sha256"
    # Scores are only meaningful against the real system state, so the
    # sandbox gets the live config and audio sockets read-only. It stays
    # isolated from the desktop, D-Bus, the network and every write path:
    # a capture can read what the user's session sees but cannot change it.
    uid=$(id -u)
    runtime=/run/user/$uid
    live=(
        --dir /tmp/home --dir /tmp/home/.config
        --ro-bind "$HOME/.config" /tmp/home/.config
    )
    for socket in pipewire-0 pipewire-0-manager pulse; do
        if [[ -e $runtime/$socket ]]; then
            live+=(--ro-bind "$runtime/$socket" "/tmp/runtime/$socket")
        fi
    done
    if [[ ${PARITY_ISOLATED:-0} == 1 ]]; then
        live=()
    fi
    # Isolate D-Bus, network, device nodes, the real desktop sockets and config.
    # Only the fresh output tree is writable on the host.
    exec bwrap --die-with-parent --unshare-all --ro-bind / / \
        --dev /dev --proc /proc --tmpfs /run --tmpfs /tmp \
        "${live[@]}" \
        --bind "$output" /tmp/results --ro-bind "$script" /tmp/capture \
        --ro-bind "$svelte" /tmp/bos-settings --ro-bind "$slint" /tmp/bos-settings-slint \
        --clearenv --setenv PATH /usr/bin:/bin --setenv LANG C.UTF-8 \
        --setenv HOME /tmp/home --setenv USER parity \
        --setenv XDG_RUNTIME_DIR /tmp/runtime \
        --setenv PARITY_LIVE "${PARITY_ISOLATED:-0}" \
        --setenv PARITY_WIDTHS "${PARITY_WIDTHS:-1920 960 860}" \
        --setenv SLINT_ARGS "${SLINT_ARGS:-}" \
        --setenv SVELTE_SETTLE "${SVELTE_SETTLE:-5}" \
        --setenv WLR_BACKENDS headless --setenv WLR_HEADLESS_OUTPUTS 1 \
        --setenv WLR_RENDERER pixman --setenv WLR_LIBINPUT_NO_DEVICES 1 \
        --setenv GDK_BACKEND wayland --setenv WEBKIT_DISABLE_COMPOSITING_MODE 1 \
        --setenv SLINT_BACKEND winit-software --setenv NO_AT_BRIDGE 1 \
        --setenv BOS_SETTINGS_PARITY_MARKER 1 \
        /usr/bin/bash -c 'mkdir -p "$HOME" "$XDG_RUNTIME_DIR" /tmp/fakebin
            # A privileged read on load (ufw status) must never reach the real
            # polkit agent, so pkexec is a stub inside the capture only.
            printf "#!/bin/sh\necho \"pkexec is disabled during parity captures\" >&2\nexit 126\n" > /tmp/fakebin/pkexec
            chmod +x /tmp/fakebin/pkexec
            export PATH=/tmp/fakebin:$PATH
            exec dbus-run-session -- bash /tmp/capture --sandbox "$@"' bash "$@" \
        > "$output/session.log" 2>&1
fi
shift
if [[ ${HOME:-} != /tmp/home || ${XDG_RUNTIME_DIR:-} != /tmp/runtime \
    || ${WLR_BACKENDS:-} != headless || ! -x /tmp/bos-settings || ! -x /tmp/bos-settings-slint \
    || ! -d /tmp/results || -n ${WAYLAND_DISPLAY:-}${DISPLAY:-}${SWAYSOCK:-} ]]; then
    echo "The capture worker requires the private Bubblewrap session." >&2
    exit 2
fi

widths=(${PARITY_WIDTHS:-1920 960 860})
views=("$@")
if (( ${#views[@]} == 0 )); then
    views=(home network bluetooth sharing displays sound power mouse keyboard printers
        appearance desktop lock notifications defaults getapps startup updates restore
        storage memory privacy users datetime a11y about)
fi
for view in "${views[@]}"; do
    [[ $view =~ ^[a-z0-9-]+$ ]] || exit 2
done
printf '%s\n' "${views[@]}" > /tmp/results/views.txt
mkdir /tmp/results/{svelte,slint}
cat > /tmp/sway.conf <<'EOF'
xwayland disable
default_border none
output HEADLESS-1 resolution 1920x1200
seat seat0 hide_cursor 1
EOF
sway -c /tmp/sway.conf > /tmp/results/sway.log 2>&1 &
compositor=$!
app=
cleanup() {
    if [[ -n $app ]]; then kill "$app" 2>/dev/null || true; fi
    kill "$compositor" 2>/dev/null || true
}
trap cleanup EXIT
for (( attempt=0; attempt<100; attempt++ )); do
    sockets=("$XDG_RUNTIME_DIR"/sway-ipc.*.sock)
    wayland=("$XDG_RUNTIME_DIR"/wayland-*[0-9])
    if [[ -S ${sockets[0]} && -S ${wayland[0]} ]]; then break; fi
    kill -0 "$compositor"
    sleep .1
done
[[ -S ${sockets[0]} && -S ${wayland[0]} ]]
export SWAYSOCK=${sockets[0]} WAYLAND_DISPLAY=${wayland[0]##*/}

failed=0
rendered() {
    python3 - "$1" "$2" <<'PY'
import sys
import numpy as np
from PIL import Image

image = np.asarray(Image.open(sys.argv[1]).convert("L"))
width = int(sys.argv[2])
# Only the content area: below 900px the sidebar is a 64px rail.
left = 64 if width < 900 else 236
sys.exit(0 if image[:, left + 8:].std() >= 2 else 1)
PY
}
for view in "${views[@]}"; do
    for width in "${widths[@]}"; do
        for frontend in svelte slint; do
            name="$view-$width"
            binary=/tmp/bos-settings
            extra=()
            if [[ $frontend == slint ]]; then
                binary+=-slint
                read -r -a extra <<< "${SLINT_ARGS:-}"
            fi
            "$binary" "${extra[@]}" --page "$view" > "/tmp/results/$frontend/$name.log" 2>&1 &
            app=$!
            container=
            for (( attempt=0; attempt<120; attempt++ )); do
                container=$(swaymsg -rt get_tree | jq -r --argjson pid "$app" \
                    '.. | objects | select(.pid? == $pid and .type == "con") | .id')
                if [[ -n $container ]]; then break; fi
                if ! kill -0 "$app" 2>/dev/null; then break; fi
                sleep .1
            done
            if [[ -z $container ]]; then
                echo "$frontend $name: no window appeared" >&2
                kill "$app" 2>/dev/null || true
                wait "$app" || true
                app=
                failed=1
                continue
            fi
            if ! swaymsg -r "[con_id=$container] floating enable, resize set $width 1200, move position 0 0" \
                | jq -e 'all(.[]; .success)' >/dev/null; then
                echo "$frontend $name: could not resize window" >&2
            fi
            # Give the frontends time to complete asynchronous initial reads.
            sleep 2
            if [[ $frontend == slint ]]; then
                for (( attempt=0; attempt<1200; attempt++ )); do
                    if grep -q "PAGE READY $view" "/tmp/results/$frontend/$name.log"; then break; fi
                    if ! kill -0 "$app" 2>/dev/null; then break; fi
                    sleep .1
                done
                if ! grep -q "PAGE READY $view" "/tmp/results/$frontend/$name.log"; then
                    echo "$frontend $name: page load never reported ready" >&2
                    failed=1
                fi
            else
                # The shipping app has no ready marker; the original harness
                # used seven seconds for its narrow-width references.
                sleep "${SVELTE_SETTLE:-5}"
            fi
            for (( attempt=0; attempt<20; attempt++ )); do
                rect=$(swaymsg -rt get_tree | jq -r --argjson id "$container" \
                    '.. | objects | select(.id? == $id) | .rect | "\(.x),\(.y) \(.width)x\(.height)"')
                if [[ $rect == "0,0 ${width}x1200" ]]; then break; fi
                swaymsg -r "[con_id=$container] resize set $width 1200, move position 0 0" >/dev/null
                sleep .1
            done
            if [[ $rect != "0,0 ${width}x1200" ]]; then
                echo "$frontend $name: compositor reported unexpected geometry: $rect" >&2
                failed=1
            elif timeout 75 bash -c "$(declare -f rendered); for i in {1..240}; do
                    timeout 10 grim -g '$rect' '/tmp/results/$frontend/$name.png' || exit 1
                    rendered '/tmp/results/$frontend/$name.png' '$width' && exit 0
                    sleep .25
                done; exit 1"; then
                echo "Captured $frontend $view at ${width}x1200"
            else
                echo "$frontend $name: content never rendered" >&2
                failed=1
            fi
            kill "$app"
            wait "$app" || true
            app=
        done
    done
done

exit "$failed"
