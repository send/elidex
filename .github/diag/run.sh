#!/bin/bash
# One build, three ways to start: at once, after _NET_SUPPORTING_WM_CHECK, after openbox ran its --startup command.
set -u
export DISPLAY=:1 MESA_SHADER_CACHE_DISABLE=true
nproc; hello=$(find /w/builds -name hello); sha256sum "$hello"
now() { date +%s%N; }
for mode in none:5 wmcheck:15 startup:15; do
  good=0 bad=0
  for n in $(seq "${mode#*:}"); do
    dir=$(mktemp -d); mkdir -p /tmp/.X11-unix
    export HOME=$dir XDG_RUNTIME_DIR=$dir XDG_CACHE_HOME=$dir/cache XDG_CONFIG_HOME=$dir/config XDG_DATA_HOME=$dir/data
    Xtigervnc :1 -geometry 1280x800 -depth 24 -rfbport -1 -rfbunixpath $dir/vnc.sock -SecurityTypes None > $dir/x.log 2>&1 & x=$!
    until [ -S /tmp/.X11-unix/X1 ] && [ -S $dir/vnc.sock ]; do sleep 0.1; done
    t0=$(now)
    openbox --config-file /w/.github/diag/openbox.xml --startup "touch $dir/wm-ready" > $dir/ob.log 2>&1 & ob=$!
    case $mode in
      wmcheck*) until xprop -root _NET_SUPPORTING_WM_CHECK 2> /dev/null | grep -q '# 0x'; do sleep 0.02; done ;;
      startup*) until [ -e $dir/wm-ready ]; do sleep 0.02; done ;;
    esac
    waited=$(( ($(now) - t0) / 1000000 ))
    "$hello" /w/.github/diag/page.html > $dir/hello.log 2>&1 & h=$!
    ok=
    for i in $(seq 100); do   # the guest's own condition: the active window is mapped and is hello's
      id=$(xprop -root _NET_ACTIVE_WINDOW 2> /dev/null | grep -o '0x[0-9a-f]*[1-9a-f][0-9a-f]*$') &&
        xwininfo -id "$id" | grep -q 'Map State: IsViewable' &&
        [ "$(xprop -id "$id" _NET_WM_PID | grep -o '[0-9]*$')" = "$h" ] && { ok=1; break; }
      sleep 0.1
    done
    line="$mode $n: waited $waited ms, wm-ready $([ -e $dir/wm-ready ] && echo $(( ($(stat -c %.9Y $dir/wm-ready | tr -d .) - t0) / 1000000 )) || echo never) ms, "
    if [ -n "$ok" ]; then good=$((good + 1)); echo "$line window at $(( ($(now) - t0) / 1000000 )) ms"
    else
      bad=$((bad + 1)); echo "$line NO window; openbox $(ps -o stat= -p $ob)"
      id=$(xwininfo -root -tree | grep '"elidex"' | grep -o '0x[0-9a-f]*' | head -1)
      [ -z "$id" ] || { xwininfo -id "$id" | grep -E 'Map State|Override'; xprop -id "$id" WM_STATE _NET_WM_PID; }
    fi
    kill -9 $h $ob $x 2> /dev/null; wait 2> /dev/null; rm -f /tmp/.X11-unix/X1 /tmp/.X1-lock
  done
  echo "RESULT $mode good=$good bad=$bad"
done
