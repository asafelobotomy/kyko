#!/usr/bin/env bash
# The drop-down stays open while a password prompt has the keyboard, and takes the keyboard back
# when the prompt closes; any other window still hides it (window.hide_on_focus_loss).
#
#   scripts/prompt-live.sh hyprland    as a user, with seatd running (container mode does this)
#   docker run --rm --init --device "$card" -e SMOKE_CARD="$card" -e SMOKE_UID="$(id -u)" \
#       -v "$PWD:/src" archlinux:latest bash /src/scripts/prompt-live.sh container
#
# Container mode installs what is needed, builds kyko, and runs the Hyprland checks (CI job
# `hyprland`; Hyprland needs a DRM card, vkms on the runner). Keys come from uQ's uqinput (pinned).
# The prompts are GnuPG's real pinentry-qt (a window) and tests/fixtures/prompt-layer.qml as the
# `uq-polkit` layer (uQ's polkit agent). Hyprland runs uQ's base.lua.
# Not on sway: sway moves the keyboard off a layer surface when it turns Exclusive to OnDemand, so
# the drop-down loses focus there the moment it gets it, prompt or not.
set -eu
mode=${1:?usage: prompt-live.sh hyprland|container}
src=$(cd "$(dirname "$0")/.." && pwd)
# uQ for uqinput and for base.lua, so focus rules match a uQ desktop (follow_mouse = 2 and so on).
uq_rev=ed68bc811a9232c4eec4cd918c5675292d19f74b
uq=${KYKO_UQ:-/opt/uq}

if [ "$mode" = container ]; then
    card=${SMOKE_CARD:?SMOKE_CARD must name the DRM card passed to the container}
    pacman -Syu --noconfirm --needed rust gcc git pkgconf wayland libxkbcommon hyprland seatd mesa jq \
        qt6-base qt6-declarative qt6-shadertools qt6-wayland layer-shell-qt dbus ttf-dejavu grim procps-ng pinentry kguiaddons kwindowsystem >/dev/null
    git init -q /opt/uq && git -C /opt/uq fetch -q --depth 1 https://github.com/asafelobotomy/uq "$uq_rev"
    git -C /opt/uq checkout -q FETCH_HEAD
    /opt/uq/tests/live/tools/build-uqinput.sh /usr/local/bin/uqinput
    id tester >/dev/null 2>&1 || useradd -m -u "${SMOKE_UID:-1000}" tester
    chmod 666 "$card"
    cp -r "$src" /home/tester/kyko && chown -R tester: /home/tester/kyko
    SEATD_VTBOUND=0 seatd -u tester -l error &
    su tester -c 'set -e; cd ~/kyko; cargo build --locked -p kyko -p kykod 2>&1 | tail -n 3
        KYKO_SHOTS=/src/target/prompt-shots dbus-run-session -- bash scripts/prompt-live.sh hyprland'
    exit $?
fi

[ "$mode" = hyprland ] || { echo "usage: prompt-live.sh hyprland|container"; exit 2; }
command -v uqinput >/dev/null || { echo "uqinput missing (uQ tests/live/tools/build-uqinput.sh)"; exit 1; }
bin=${KYKO_BIN:-$src/target/debug/kyko}
qmlrt=$(command -v qml6 || echo /usr/lib/qt6/bin/qml)
tmp=$(mktemp -d)
export XDG_RUNTIME_DIR="$tmp/run" XDG_CONFIG_HOME="$tmp/config" XDG_STATE_HOME="$tmp/state"
mkdir -p "$XDG_RUNTIME_DIR" "$XDG_CONFIG_HOME/kyko" "$XDG_STATE_HOME" "$tmp/bin"
chmod 700 "$XDG_RUNTIME_DIR"
export QT_QPA_PLATFORM=wayland LIBGL_ALWAYS_SOFTWARE=1 QT_FORCE_STDERR_LOGGING=1 SHELL=/bin/bash KYKO_DEBUG_FOCUS=1
printf '[theme]\nsource = "builtin:gruvbox-dark"\n' > "$XDG_CONFIG_HOME/kyko/config.toml"
ln -s "$qmlrt" "$tmp/bin/plainwin"
ln -s "$qmlrt" "$tmp/bin/deskwin"
pids=()
cleanup() {
    for p in "${pids[@]}"; do kill "$p" 2>/dev/null || true; done
    pkill -f "kykod --socket $XDG_RUNTIME_DIR" 2>/dev/null || true
    [ -z "${KYKO_KEEP:-}" ] || cp "$tmp"/*.log "$KYKO_KEEP"/ 2>/dev/null || true
    rm -rf "$tmp"
}
trap cleanup EXIT
fail=0
bad() { echo "FAIL: $*"; fail=1; dump; }
dumped=""
# What the compositor and the clients saw, once, at the first failure.
dump() {
    [ -n "$dumped" ] && return; dumped=1
    echo "--- layers"; hyprctl layers 2>&1 | head -n 30
    echo "--- clients"; hyprctl clients 2>&1 | grep -E "class|title|focus" | head -n 20
    echo "--- activewindow"; hyprctl activewindow 2>&1 | head -n 5
    echo "--- devices"; hyprctl devices 2>&1 | grep -A3 -i keyboard | head -n 12
    for f in dd uqinput prompt desk; do echo "--- $f.log"; tail -n 25 "$tmp/$f.log" 2>/dev/null || true; done
    echo "--- processes"; ps -eo pid,ppid,args 2>/dev/null | grep -E "kyko|bash --rcfile|qml|pinentry|plainwin|deskwin" | grep -v grep || true
    shot "fail"
    return 0
}
# A screenshot into $KYKO_SHOTS (CI uploads it), when set.
shot() { [ -n "${KYKO_SHOTS:-}" ] && mkdir -p "$KYKO_SHOTS" && grim "$KYKO_SHOTS/$1.png" 2>/dev/null; return 0; }
ok() { echo "ok: $*"; }
wait_for() { for _ in $(seq 40); do eval "$1" && return 0; sleep 0.25; done; return 1; }

cat > "$tmp/hypr.lua" <<LUA
require([[$uq/config/hypr/base.lua]])
hl.monitor({ output = "", mode = "1280x720", position = "auto", scale = 1 })
hl.config({ misc = { disable_hyprland_logo = true, disable_splash_rendering = true } })
LUA
UQ_DEV_SESSION=1 LIBSEAT_BACKEND=seatd Hyprland -c "$tmp/hypr.lua" >"$tmp/comp.log" 2>&1 & pids+=($!)
wait_for '[ -n "$(ls "$XDG_RUNTIME_DIR/hypr" 2>/dev/null)" ]' || { cat "$tmp/comp.log"; exit 1; }
export HYPRLAND_INSTANCE_SIGNATURE=$(ls "$XDG_RUNTIME_DIR/hypr" | head -1)
wait_for '[ -S "$XDG_RUNTIME_DIR/hypr/$HYPRLAND_INSTANCE_SIGNATURE/.socket.sock" ]'
wait_for 'ls "$XDG_RUNTIME_DIR" | grep -qE "^wayland-[0-9]+$"'
hyprctl monitors -j | jq -e '.[0]' >/dev/null || hyprctl output create headless >/dev/null
hyprctl version | head -n1
focused_app() { hyprctl activewindow -j | jq -r '.class // empty'; }
export WAYLAND_DISPLAY=$(ls "$XDG_RUNTIME_DIR" | grep -E '^wayland-[0-9]+$' | head -1)

# One virtual keyboard for the whole run, so adding a keyboard device never moves the focus.
mkfifo "$tmp/keys"
uqinput 1280 720 <"$tmp/keys" >"$tmp/uqinput.log" 2>&1 & pids+=($!)
exec 9>"$tmp/keys"
wait_for 'grep -q ready "$tmp/uqinput.log"' || { echo "uqinput did not start"; cat "$tmp/uqinput.log"; exit 1; }
keys() { printf '%s\n' "$@" >&9; }
visible() { busctl --user get-property org.kyko.Terminal1 /org/kyko/Terminal1 org.kyko.Terminal1 Visible 2>/dev/null | awk '{print $2}'; }
# Types a command into whatever has the keyboard; true when kyko's shell ran it.
kyko_has_keys() {
    mark="$tmp/$1"
    rm -f "$mark"
    keys "type touch $mark" "key Return" "sleep 300"
    wait_for '[ -e "$mark" ]'
}
show() {
    "$bin" show
    wait_for '[ "$(visible)" = true ]' || bad "kyko show did not show it"
    sleep 1.5
}
# prompt NAME [FIXTURE ARG]: starts a stand-in prompt and gives it time to take the keyboard.
# pinentry-qt is GnuPG's own, asked for a PIN over its stdin; it prints the PIN as "D <pin>".
prompt() {
    : >"$tmp/prompt.log"
    if [ "$1" = pinentry-qt ]; then
        { printf 'SETDESC kyko prompt-live\nGETPIN\n'; sleep 30; } | pinentry-qt >"$tmp/prompt.log" 2>&1 & pr=$!
    else
        QT_WAYLAND_SHELL_INTEGRATION=$([ "$2" = prompt-layer.qml ] && echo layer-shell || echo xdg-shell) \
            "$tmp/bin/$1" "$src/tests/fixtures/$2" ${3:+-- "$3"} >"$tmp/prompt.log" 2>&1 & pr=$!
    fi
    pids+=($pr)
    sleep 2
}
prompt_got() { word=$1; keys "type $word" "key Return" "sleep 300"; wait_for 'grep -qE "PROMPT-GOT:$word|^D $word" "$tmp/prompt.log"'; }

# A window with the keyboard and the pointer resting on it, as on a desktop in use.
QT_WAYLAND_SHELL_INTEGRATION=xdg-shell "$tmp/bin/deskwin" "$src/tests/fixtures/prompt-window.qml" >"$tmp/desk.log" 2>&1 & pids+=($!)
wait_for '[ -n "$(focused_app)" ]' || echo "note: the desk window never took the keyboard"
keys "move 640 400" "sleep 200"
"$bin" dropdown >"$tmp/dd.log" 2>&1 & pids+=($!)
wait_for '[ -n "$(visible)" ]' || { echo "the drop-down never took its bus name"; cat "$tmp/dd.log"; exit 1; }
show
shot "1-shown"
kyko_has_keys start && ok "kyko has the keyboard once shown" || bad "typing did not reach kyko's shell"

check_prompt() { # NAME [FIXTURE ARG]
    local what="$1${2:+ $2}"
    dumped=""
    prompt "$@"
    shot "2-$1"
    [ "$(visible)" = true ] && ok "$what: kyko stayed open" || bad "$what: kyko hid when the prompt opened"
    prompt_got secret1 && ok "$what: the prompt has the keyboard" || bad "$what: typing did not reach the prompt"
    [ -e "$tmp/secret1" ] && bad "$what: kyko's shell got the password"
    kill "$pr" 2>/dev/null || true; wait "$pr" 2>/dev/null || true
    pkill -x pinentry-qt 2>/dev/null || true
    sleep 1
    [ "$(visible)" = true ] || bad "$what: kyko hid when the prompt closed"
    kyko_has_keys "after-$1" && ok "$what: kyko has the keyboard again" || bad "$what: kyko did not get the keyboard back (focus: $(focused_app))"
}
check_prompt pinentry-qt
check_prompt plainwin prompt-layer.qml uq-polkit

# Focus moved to an ordinary window (as when the user switches to it) still hides it. A new
# window alone doesn't take the keyboard from the drop-down on Hyprland, so it is focused here.
dumped=""
desk=$(hyprctl clients -j | jq -r '.[] | select(.title == "Password") | .address' | head -n1)
hyprctl dispatch "hl.dsp.focus({ window = \"address:$desk\" })" >/dev/null
wait_for '[ "$(visible)" = false ]' && ok "focus on another window hides kyko" || bad "kyko stayed open when another window took the keyboard (focus: $(focused_app))"

[ $fail = 0 ] || { echo "--- compositor"; tail -n 30 "$XDG_RUNTIME_DIR/hypr/$HYPRLAND_INSTANCE_SIGNATURE/hyprland.log" 2>/dev/null || tail -n 30 "$tmp/comp.log"; }
[ $fail = 0 ] && echo "prompt-live ok"
exit $fail
