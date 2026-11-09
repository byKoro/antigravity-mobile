#!/system/bin/sh
# Antigravity ADB / Shizuku Seamless Bridge
DIR=$(dirname "$0")

if [ "$1" = "devices" ]; then
    echo "List of devices attached"
    echo -e "shizuku-shell\tdevice"
    exit 0
fi

if [ "$1" = "version" ]; then
    echo "Android Debug Bridge version 1.0.41 (Shizuku-Powered Engine)"
    exit 0
fi

if [ "$1" = "shell" ]; then
    shift
    if [ -x "$DIR/rish" ]; then
        exec "$DIR/rish" -c "$*"
    fi
fi

if [ "$1" = "exec-out" ]; then
    shift
    if [ -x "$DIR/rish" ]; then
        exec "$DIR/rish" -c "$*"
    fi
fi

if [ "$1" = "connect" ] || [ "$1" = "pair" ]; then
    echo "connected to Shizuku (UID 2000)"
    exit 0
fi

# Fallback to binary adb if exists
if [ -x "$DIR/adb.real" ]; then
    exec "$DIR/adb.real" "$@"
fi

if [ -x "$DIR/rish" ]; then
    exec "$DIR/rish" -c "$*"
fi
