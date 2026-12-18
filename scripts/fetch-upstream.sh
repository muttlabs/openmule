#!/usr/bin/env sh
# Shallow-clones the upstream eMule and aMule sources used as protocol
# references. They are GPL code and must stay OUTSIDE this repository.
set -eu
dest="${1:-$(cd "$(dirname "$0")/../.." && pwd)/_upstream}"
mkdir -p "$dest"
clone() { # url dir [branch]
  if [ -d "$dest/$2/.git" ]; then
    echo "$2: already present in $dest/$2"
  else
    git clone --depth 1 ${3:+--branch "$3"} "$1" "$dest/$2"
  fi
}
clone https://github.com/irwir/eMule.git emule eMule_v0.72a-community
clone https://github.com/amule-org/amule.git amule
echo "Upstream sources in $dest"
