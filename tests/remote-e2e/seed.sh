#!/bin/sh
# Seed a machine of the run (README.md) with projects, as its `ubuntu` user: `remote-e2e-seed WORKSPACE:PROJECT…`,
# each project a git repository under ~/work with tasks (one in progress), a document and a review of its last
# commit, listed in WORKSPACE (made when it isn't `default`). Never run by CI.
set -eu

for entry in "$@"; do
  workspace=${entry%%:*}
  project=${entry#*:}
  key=$(printf '%s' "$project" | tr '[:lower:]' '[:upper:]')
  dir="$HOME/work/$project"
  mkdir -p "$dir/docs"
  cd "$dir"
  git init -q -b main
  git config user.name "Dev on $(hostname)"
  git config user.email "dev@$(hostname).invalid"
  printf '{"project":"%s","key":"%s","description":"%s on %s"}\n' "$project" "$key" "$project" "$(hostname)" > /tmp/meta.json
  atm db init --meta-file /tmp/meta.json > /dev/null
  printf '# %s\n\nNotes kept on %s.\n' "$project" "$(hostname)" > docs/notes.md
  git add -A
  git commit -q -m "Start $project"
  cat > /tmp/tasks.json <<EOF
[
  {"id": "new-1", "name": "Sketch the $project plan", "type": "docs", "priority": "P1",
   "description": "Write the plan in [the notes](docs/notes.md)."},
  {"id": "new-2", "name": "Build the $project parser", "type": "feature", "priority": "P2",
   "description": "Parse the input.", "dependencies": ["new-1"]},
  {"id": "new-3", "name": "Fix the $project crash", "type": "bugfix", "priority": "P1",
   "description": "It crashes on an empty file."}
]
EOF
  atm task add --json-file /tmp/tasks.json > /dev/null
  atm task state "$key-3" in_progress > /dev/null
  printf '\n## Plan\n\nParse, then check.\n' >> docs/notes.md
  git commit -q -a -m "Plan $project"
  atm review create --title "The $project plan" --range HEAD~1..HEAD > /dev/null
  if [ "$workspace" != default ]; then
    atm workspace create "$workspace" > /dev/null 2>&1 || true
    atm workspace add-project "$workspace" "$dir" > /dev/null
    atm workspace remove-project default "$dir" > /dev/null
  fi
done
atm workspace list
