#!/bin/sh
# A Docker script's command (package.json: build:atm-linux, test:e2e:visual, test:e2e:visual:update), run in its
# container on the checkout mounted at /repo. The container runs as root (it installs pnpm globally; its volumes are
# root's), so what the command writes in the checkout is root's: on Linux the user's own builds and Playwright runs
# then fail on it (ATM-1162). Once the command ends, however it ends, everything root owns in the checkout is given
# back to HOST_ID (the user's uid:gid, which the script passes), and the command's exit code is kept.
#
# .git is never written here, and target/ (the host's builds) is large: both are left out, but for target/linux, the
# container's own build. The volumes mounted under /repo (node_modules) are other file systems: -xdev leaves them out.
"$@"
code=$?
if [ -n "$HOST_ID" ]; then
  find /repo -xdev \( -path /repo/.git -o -path /repo/target \) -prune -o -user 0 -exec chown -h "$HOST_ID" {} +
  if [ -d /repo/target/linux ]; then find /repo/target/linux -xdev -user 0 -exec chown -h "$HOST_ID" {} +; fi
fi
exit "$code"
