#!/usr/bin/env bash
# Run under dbus-run-session and xvfb-run. Wayland is a separate real compositor;
# Xvfb supplies only its outer display and input, never a Wayland substitute.
set -euo pipefail
session=$1
binary=$2
fixture=$3
scratch=$4
mkdir -p "$scratch/runtime"
chmod 700 "$scratch/runtime"
export XDG_RUNTIME_DIR="$scratch/runtime"
export XDG_CONFIG_HOME="$scratch/config-home"
export XDG_DATA_HOME="$scratch/data-home"
export XDG_CACHE_HOME="$scratch/cache-home"
export PYTHONPYCACHEPREFIX="$scratch/python-cache"
export GSETTINGS_BACKEND=memory
export GTK_A11Y=always
export NO_AT_BRIDGE=0
export LIBGL_ALWAYS_SOFTWARE=1
: "${DBUS_SESSION_BUS_ADDRESS:?private session bus required}"
: "${DISPLAY:?native X11 display required}"
: "${XAUTHORITY:?private X11 authorization required}"
wm_pid=
compositor_pid=
portal_pid=
stop_process() {
  local child=$1
  kill "$child" 2>/dev/null || true
  for _ in {1..20}; do
    if ! kill -0 "$child" 2>/dev/null; then wait "$child" 2>/dev/null || true; return; fi
    sleep 0.1
  done
  kill -KILL "$child" 2>/dev/null || true
  wait "$child" 2>/dev/null || true
}
cleanup() {
  if [[ -n "$portal_pid" ]]; then stop_process "$portal_pid"; fi
  if [[ -n "$compositor_pid" ]]; then stop_process "$compositor_pid"; fi
  if [[ -n "$wm_pid" ]]; then stop_process "$wm_pid"; fi
}
trap cleanup EXIT
if [[ "$session" == wayland ]]; then
  cat > "$scratch/sway.conf" <<'CONFIG'
xwayland disable
focus_follows_mouse no
output * mode 1600x1100
CONFIG
  # This is a private Xvfb. Leave it unmanaged so native input can go
  # directly to the single outer Sway window without EWMH activation or a title lookup.
  before=$(xwininfo -root -children)
  WLR_BACKENDS=x11 WLR_RENDERER=pixman \
    sway --unsupported-gpu --debug --config "$scratch/sway.conf" > "$scratch/compositor.log" 2>&1 &
  compositor_pid=$!
  socket=
  for _ in {1..100}; do
    for candidate in "$XDG_RUNTIME_DIR"/wayland-*; do
      if [[ -S "$candidate" ]]; then socket=${candidate##*/}; break; fi
    done
    if [[ -n "$socket" ]]; then break; fi
    if ! kill -0 "$compositor_pid" 2>/dev/null; then cat "$scratch/compositor.log"; exit 1; fi
    sleep 0.1
  done
  test -n "$socket"
  export WAYLAND_DISPLAY="$socket"
  export XDG_CURRENT_DESKTOP=sway
  export XDG_SESSION_TYPE=wayland
  export GDK_BACKEND=wayland
  # Only consider newly created, viewable root children. The X11 backend is
  # the only client that should create a window on this display in this phase.
  outer=
  for _ in {1..100}; do
    if ! kill -0 "$compositor_pid" 2>/dev/null; then cat "$scratch/compositor.log"; exit 1; fi
    mapfile -t windows < <(xwininfo -root -children | sed -n 's/^[[:space:]]*\(0x[[:xdigit:]]*\).*/\1/p')
    candidates=()
    for window in "${windows[@]}"; do
      if ! rg -q "^[[:space:]]*$window([[:space:]]|$)" <<< "$before" \
        && xwininfo -id "$window" 2>/dev/null | rg 'Map State: IsViewable' > /dev/null; then
        candidates+=("$window")
      fi
    done
    if (( ${#candidates[@]} > 1 )); then
      echo 'More than one new visible X11 window on the private compositor display' >&2
      break
    fi
    if (( ${#candidates[@]} == 1 )); then
      outer=${candidates[0]}
      break
    fi
    sleep 0.1
  done
  if [[ -z "$outer" ]]; then
    xwininfo -root -tree > "$scratch/failure-x11-tree.txt"
    echo 'No unique new visible native compositor output on the private X11 display' >&2
    exit 1
  fi
  timeout 5s xdotool windowfocus "$outer"
  focused=$(timeout 5s xdotool getwindowfocus -f)
  if (( focused != outer )); then
    echo "The nested compositor did not receive X11 input focus: wanted $outer, got $focused" >&2
    exit 1
  fi
  if ! rg -qi 'Creating pixman renderer|pixman' "$scratch/compositor.log"; then
    cat "$scratch/compositor.log"
    echo 'Wayland compositor did not establish its requested Pixman composition backend' >&2
    exit 1
  fi
  # Hosted Xvfb supplies no DRM render FD. Pixman composes the real native
  # surfaces; AuditoryLab itself must still produce NativeOpenGL frames through
  # Winit/FemtoVG, independently asserted by the application's rendering notifier.
  timeout 5s wayland-info > "$scratch/compositor-protocols.txt"
  for protocol in zxdg_exporter_v2 zxdg_importer_v2; do
    if ! rg -q "$protocol" "$scratch/compositor-protocols.txt"; then
      echo "Wayland compositor lacks required native parent protocol $protocol" >&2
      exit 1
    fi
  done
else
  openbox --sm-disable > "$scratch/window-manager.log" 2>&1 &
  wm_pid=$!
  wm_ready=
  for _ in {1..100}; do
    if ! kill -0 "$wm_pid" 2>/dev/null; then cat "$scratch/window-manager.log"; exit 1; fi
    if xprop -root _NET_SUPPORTED 2>/dev/null | rg -q '(^|[ ,])_NET_ACTIVE_WINDOW([, ]|$)'; then
      wm_ready=yes
      break
    fi
    sleep 0.1
  done
  if [[ -z "$wm_ready" ]]; then
    xprop -root _NET_SUPPORTED > "$scratch/failure-window-manager.txt"
    echo 'Native window manager did not establish EWMH activation support' >&2
    exit 1
  fi
  unset WAYLAND_DISPLAY
  export XDG_CURRENT_DESKTOP=GNOME
  export XDG_SESSION_TYPE=x11
  export GDK_BACKEND=x11
fi
# The portal and its GTK implementation must inherit this actual session.
mkdir -p "$XDG_CONFIG_HOME/xdg-desktop-portal"
printf '[preferred]\ndefault=gtk\norg.freedesktop.impl.portal.FileChooser=gtk\n' > "$XDG_CONFIG_HOME/xdg-desktop-portal/portals.conf"
dbus-update-activation-environment DISPLAY XAUTHORITY GDK_BACKEND XDG_RUNTIME_DIR XDG_CURRENT_DESKTOP XDG_SESSION_TYPE XDG_CONFIG_HOME XDG_DATA_HOME XDG_CACHE_HOME
if [[ "$session" == wayland ]]; then dbus-update-activation-environment WAYLAND_DISPLAY; fi
/usr/libexec/xdg-desktop-portal-gtk > "$scratch/portal-provider.log" 2>&1 &
portal_pid=$!
gdbus call --session --dest org.a11y.Bus --object-path /org/a11y/bus \
  --method org.freedesktop.DBus.Properties.Set org.a11y.Status IsEnabled '<true>'
/usr/bin/python3 -B crates/gui/native/wayland_surface_test.py
/usr/bin/python3 -B crates/gui/native/linux.py --binary "$binary" --fixture "$fixture" --session "$session" --scratch "$scratch"
