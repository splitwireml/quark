#!/bin/sh
# SEC-16 (L74, L75): the app must carry no entitlements at all. Usage: check-entitlements.sh <entitlements.xml>
# Fail closed: a missing or unreadable file is an error, not "no entitlements".
[ -r "$1" ] || { echo "::error::cannot read entitlements file: $1"; exit 1; }
if grep -q '<key>' "$1"; then
  echo "::error::Quark.app carries entitlements; the hardened runtime must have no exceptions"
  exit 1
fi
