#!/bin/sh
# Checks that the built agikit command loads under Node and can build and extract a game.
set -eu

cd "$(dirname "$0")/.."
# inside the repository, so that Yarn can resolve the command's dependencies
work=$(mktemp -d ./build-smoke.XXXXXX)
trap 'rm -rf "$work"' EXIT

agikit() {
  yarn node packages/cli/dist/cli.js "$@"
}

mkdir -p "$work/project/src/logic"
cat > "$work/project/agikit-project.json" <<'JSON'
{ "agiVersion": { "major": 2, "minor": 936 }, "gameId": "SMOKE" }
JSON
printf '0: a the\n1: anyword\n2: look' > "$work/project/words.txt"
echo '{"objects": [], "maxAnimatedObjects": 23}' > "$work/project/object.json"
printf 'if (said("look")) {\n  print("You see nothing.");\n}\nreturn();\n' \
  > "$work/project/src/logic/0.agilogic"

agikit build "$work/project"
# a built game has no project file, so give extract what it uses to recognize one
cp "$work/project/agikit-project.json" "$work/project/build/"
agikit extract "$work/project/build" "$work/extracted"
grep -q 'You see nothing.' "$work/extracted/src/logic/0.agilogic"
agikit formatLogic "$work/extracted/src/logic/0.agilogic" > /dev/null
echo "agikit command: OK"
