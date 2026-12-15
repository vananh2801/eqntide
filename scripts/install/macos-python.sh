#!/bin/sh
# Finder and AppleScriptTask may expose only the system PATH.
set -eu
for candidate in /opt/homebrew/bin/python3 /usr/local/bin/python3 \
    /Library/Frameworks/Python.framework/Versions/Current/bin/python3 \
    "$(command -v python3 || true)" /usr/bin/python3; do
    [ -x "$candidate" ] || continue
    # Avoid the developer tools installation prompt from Apple's stub.
    if [ "$candidate" = /usr/bin/python3 ] && [ -x /usr/bin/xcode-select ] && ! /usr/bin/xcode-select -p >/dev/null 2>&1; then
        continue
    fi
    if "$candidate" -I -c 'import sys; sys.exit(sys.version_info < (3, 9))' </dev/null 2>/dev/null; then
        exec "$candidate" -I "$@"
    fi
done
echo 'EqnTide requires Python 3.9 or newer. Install Python from Homebrew or python.org.' >&2
exit 1
