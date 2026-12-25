#!/bin/bash
# For each build: 15 starts. The screen server, the window manager and hello start as in the guest.
set -u
export DISPLAY=:1 MESA_SHADER_CACHE_DISABLE=true
nproc; free -m | head -2; dpkg-query -W tigervnc-standalone-server openbox mesa-vulkan-drivers
for hello in $(find /w/builds -name hello | sort); do
  good=0 bad=0
  echo "BUILD $hello: $(nm "$hello" 2> /dev/null | wc -l) symbols"
  for n in $(seq 15); do
    dir=$(mktemp -d); mkdir -p /tmp/.X11-unix
    export HOME=$dir XDG_RUNTIME_DIR=$dir XDG_CACHE_HOME=$dir/cache XDG_CONFIG_HOME=$dir/config XDG_DATA_HOME=$dir/data
    Xtigervnc :1 -geometry 1280x800 -depth 24 -rfbport -1 -rfbunixpath $dir/vnc.sock -SecurityTypes None > $dir/x.log 2>&1 & x=$!
    until [ -S /tmp/.X11-unix/X1 ] && [ -S $dir/vnc.sock ]; do sleep 0.1; done
    openbox > $dir/ob.log 2>&1 & ob=$!
    "$hello" /w/.github/diag/page.html > $dir/hello.log 2>&1 & h=$!
    t0=$(date +%s%N) ok=
    for i in $(seq 200); do
      id=$(xprop -root _NET_CLIENT_LIST 2> /dev/null | grep -o '0x[0-9a-f]*[1-9a-f][0-9a-f]*') && { ok=1; break; }
      kill -0 $h 2> /dev/null || break
      sleep 0.1
    done
    ms=$(( ($(date +%s%N) - t0) / 1000000 ))
    if [ -n "$ok" ]; then good=$((good + 1)); echo "start $n: window after $ms ms"
    else
      bad=$((bad + 1)); echo "start $n: NO window after $ms ms; hello alive: $(kill -0 $h 2> /dev/null && echo yes || echo no)"
      if [ "$bad" -le 2 ]; then
        echo "openbox: $(ps -o stat=,etime= -p $ob || echo gone)"
        cat $dir/hello.log $dir/ob.log; xwininfo -root -tree
        ps -L -o pid,tid,stat,pcpu,wchan:30,comm -p $h
        timeout 60 gdb -p $h -batch -ex 'set pagination off' -ex 'thread apply all bt 40' 2>&1 | grep -v '^\[New LWP'
      fi
    fi
    kill -9 $h $ob $x 2> /dev/null; wait 2> /dev/null; rm -f /tmp/.X11-unix/X1 /tmp/.X1-lock
  done
  echo "RESULT $hello good=$good bad=$bad"
done
