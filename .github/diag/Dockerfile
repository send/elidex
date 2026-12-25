FROM debian:trixie
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
  tigervnc-standalone-server openbox x11-utils gdb procps binutils \
  libx11-6 libx11-xcb1 libxcursor1 libxi6 libxrandr2 libxkbcommon0 libxkbcommon-x11-0 xkb-data \
  mesa-vulkan-drivers libvulkan1 fonts-noto-core fonts-noto-cjk fonts-liberation fonts-dejavu-core
