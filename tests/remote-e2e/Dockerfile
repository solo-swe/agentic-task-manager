# One image for every container of the run (README.md): the machines (sshd and `atm service`) and the client (the
# app under Xvfb, driven through WebKitWebDriver, and the CLI). It holds no atm: the run mounts this checkout's
# debug build, which runs here because the image is the host's Ubuntu release. Never run by CI.
FROM ubuntu:26.04@sha256:a8417def3fc37c2d8cf513fe69ef871d415a45a27847779fae461c5047710edd

RUN apt-get update \
 && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
      ca-certificates curl git openssh-server openssh-client procps \
      libwebkit2gtk-4.1-0 libgtk-3-0 webkitgtk-webdriver xvfb fonts-dejavu-core dbus-x11 \
 && rm -rf /var/lib/apt/lists/* \
 && mkdir -p /run/sshd \
 && rm -f /etc/ssh/ssh_host_*

# `ubuntu` (uid 1000) is the user on every container: the run's files, made by the host's user, are its own.
COPY start.sh /usr/local/bin/remote-e2e-start
ENTRYPOINT ["/usr/local/bin/remote-e2e-start"]
