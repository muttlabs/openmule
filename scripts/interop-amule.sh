#!/usr/bin/env bash
# Interoperability test against a real aMule, all in Docker:
#   1. openmule downloads a file shared by aMule
#   2. aMule downloads a file shared by openmule
#   3. openmule asks aMule for the list of its shared files
# Both copies are compared byte for byte. Needs Docker and curl; builds openmule:dev.
#
#   scripts/interop-amule.sh
#   AMULE_IMAGE=ngosang/amule:debug scripts/interop-amule.sh
set -euo pipefail

AMULE_IMAGE=${AMULE_IMAGE:-ngosang/amule:latest}
NET=openmule-interop
WORK=$(mktemp -d)
TOKEN=interop
OM_ENV=(-e OPENMULE_LOG=${OPENMULE_LOG:-info} -e OPENMULE_API_TOKEN=$TOKEN -e OPENMULE_AUTO_CONNECT=false -e OPENMULE_KAD=false -e OPENMULE_UPNP=false)

cleanup() {
  [ -n "${KEEP:-}" ] && { echo "kept: $WORK"; return; }
  docker rm -f om-interop om-hasher amule-interop-test >/dev/null 2>&1 || true
  docker network rm $NET >/dev/null 2>&1 || true
  rm -rf "$WORK"
}
trap cleanup EXIT
log() { printf '== %s\n' "$*"; }
api() { curl -fsS -H "Authorization: Bearer $TOKEN" "http://127.0.0.1:$1/api/v1$2" "${@:3}"; }
wait_for() { for _ in $(seq "$1"); do eval "$2" >/dev/null 2>&1 && return 0; sleep 1; done; echo "timed out: $2" >&2; return 1; }
link_of() { api "$1" /library | python3 -c "import json,sys; print(next(f['link'] for f in json.load(sys.stdin) if f['name']==sys.argv[1]))" "$2"; }

cd "$(dirname "$0")/.."
log "building openmule:dev"
docker build -q -t openmule:dev . >/dev/null
docker network create $NET >/dev/null
mkdir -p "$WORK"/amule/{conf,incoming,temp} "$WORK/share" "$WORK/out"
head -c 23456789 /dev/urandom >"$WORK/amule/incoming/from-amule.bin"
head -c 15555555 /dev/urandom >"$WORK/share/from-openmule.bin"
chmod -R a+rwX "$WORK"

# aMule's defaults drop private addresses (IP and LAN filters) and may require obfuscation
# from unknown peers. Its first start rewrites the config, so run it once, stop it, relax
# those settings for the Docker network and start it again.
log "starting aMule ($AMULE_IMAGE)"
docker run -d --name amule-interop-test --network $NET -e GUI_PWD=test -e WEBUI_PWD=test \
  -e PUID="$(id -u)" -e PGID="$(id -g)" -v "$WORK/amule/conf:/home/amule/.aMule" \
  -v "$WORK/amule/incoming:/incoming" -v "$WORK/amule/temp:/temp" "$AMULE_IMAGE" >/dev/null
amule_ready() { [ "$(docker logs amule-interop-test 2>&1 | grep -c 'Access granted')" -ge "$1" ]; }
wait_for 120 "amule_ready 1"
docker stop -t 30 amule-interop-test >/dev/null
# No sed -i.bak: aMule treats amule.conf.bak as its own backup and restores from it.
CONF="$WORK/amule/conf/amule.conf"
sed -e 's/^FilterLanIPs=1/FilterLanIPs=0/' -e 's/^IpFilterClients=1/IpFilterClients=0/' \
  -e 's/^IsClientCryptLayerRequired=1/IsClientCryptLayerRequired=0/' -e 's/^SeeShare=.*/SeeShare=0/' "$CONF" >"$CONF.new"
mv "$CONF.new" "$CONF"
docker start amule-interop-test >/dev/null
wait_for 120 "amule_ready 2"
grep -q '^IpFilterClients=0' "$WORK/amule/conf/amule.conf" || { echo "could not relax aMule's filters" >&2; exit 1; }

log "hashing aMule's file with openmule to get its ed2k link"
docker run -d --name om-hasher -p 127.0.0.1:14681:4680 -v "$WORK/amule/incoming:/data/shared:ro" \
  -e OPENMULE_SHARED_DIRS=/data/shared "${OM_ENV[@]}" openmule:dev >/dev/null
wait_for 60 "link_of 14681 from-amule.bin"
AMULE_LINK=$(link_of 14681 from-amule.bin)
docker rm -f om-hasher >/dev/null

log "starting openmule"
docker run -d --name om-interop --network $NET -p 127.0.0.1:14680:4680 \
  -v "$WORK/share:/data/shared:ro" -v "$WORK/out:/data/incoming" -e OPENMULE_SHARED_DIRS=/data/shared \
  "${OM_ENV[@]}" openmule:dev >/dev/null
wait_for 60 "link_of 14680 from-openmule.bin"
OM_LINK=$(link_of 14680 from-openmule.bin)
ip() { docker inspect "$1" -f "{{(index .NetworkSettings.Networks \"$NET\").IPAddress}}"; }
AMULE_IP=$(ip amule-interop-test)
OM_IP=$(ip om-interop)

log "openmule <- aMule"
api 14680 /links -H 'content-type: application/json' \
  -d "{\"link\":\"${AMULE_LINK}|sources,$AMULE_IP:4662|/\"}" >/dev/null
log "aMule <- openmule"
# aMule builds differ: older ones take -P, newer ones only --password-stdin.
ADD="add ${OM_LINK}|sources,$OM_IP:4662|/"
docker exec amule-interop-test amulecmd -h 127.0.0.1 -P test -c "$ADD" >/dev/null 2>&1 ||
  echo test | docker exec -i amule-interop-test amulecmd -h 127.0.0.1 --password-stdin -c "$ADD" >/dev/null

wait_for ${WAIT:-180} "cmp -s '$WORK/out/from-amule.bin' '$WORK/amule/incoming/from-amule.bin'"
log "PASS: openmule downloaded from aMule, byte-identical"
wait_for ${WAIT:-180} "cmp -s '$WORK/amule/incoming/from-openmule.bin' '$WORK/share/from-openmule.bin'"
log "PASS: aMule downloaded from openmule, byte-identical"

# aMule keeps its user hash after the version byte of preferences.dat, and marks it (byte 5 =
# 14, byte 14 = 111) when it loads it.
AMULE_USER=$(od -An -tx1 -j1 -N16 "$WORK/amule/conf/preferences.dat" | tr -d ' \n' |
  sed -E 's/^(.{10})..(.{16})../\10e\26f/')
api 14680 "/people/$AMULE_USER/friend" -X PUT -H 'content-type: application/json' \
  -d "{\"address\":\"$AMULE_IP:4662\"}" >/dev/null
LIST=$(api 14680 "/people/$AMULE_USER/browse" -X POST | python3 -c 'import json,sys; print(json.load(sys.stdin)["id"])')
wait_for 60 "api 14680 /searches/$LIST | grep -q from-amule.bin"
log "PASS: aMule showed its shared files to openmule"
