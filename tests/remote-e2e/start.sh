#!/bin/sh
# What each container of the run starts as (compose.yaml's ROLE): a machine (sshd, and `atm service` for the
# `ubuntu` user, whose socket corridor's bridge reaches), or the client (Xvfb, and WebKitWebDriver, which starts the
# app for each session the run opens). Never run by CI.
set -eu

case "${ROLE:-machine}" in
  machine)
    # A host key of the container's own, made on its first start (none is in the image), kept across a stop.
    ssh-keygen -A
    cat > /etc/ssh/sshd_config.d/remote-e2e.conf <<EOF
Port ${SSH_PORT:-22}
PasswordAuthentication no
KbdInteractiveAuthentication no
PermitRootLogin no
AuthorizedKeysFile /run/remote-e2e/authorized_keys
EOF
    (cd /home/ubuntu && runuser -u ubuntu -- atm service start --all)
    exec /usr/sbin/sshd -D -e
    ;;
  client)
    Xvfb :99 -screen 0 1440x900x24 -nolisten tcp &
    exec runuser -u ubuntu -- env HOME=/home/ubuntu DISPLAY=:99 TAURI_WEBVIEW_AUTOMATION=true \
      dbus-run-session -- WebKitWebDriver --host=0.0.0.0 --port=4444
    ;;
  *)
    echo "unknown ROLE ${ROLE}" >&2
    exit 64
    ;;
esac
