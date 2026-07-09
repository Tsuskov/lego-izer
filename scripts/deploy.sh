#!/bin/sh
# Veröffentlicht web/ als gh-pages-Branch (GitHub Pages),
# gleiches Muster wie talos-forge/scripts/deploy.sh.
set -eu
cd "$(dirname "$0")/.."

scripts/build-web.sh

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

rsync -a web/ "$tmp/"
touch "$tmp/.nojekyll"

git -C "$tmp" init -q -b gh-pages
git -C "$tmp" add -A
git -C "$tmp" commit -qm "deploy $(git rev-parse --short HEAD) $(date +%Y-%m-%d)"
git -C "$tmp" push -qf "$(git remote get-url origin)" gh-pages

echo "gh-pages aktualisiert"
