#!/bin/sh
set -eu

if [ -z "${ANDROID_HOME:-}" ]; then
  if [ -d "$HOME/Library/Android/sdk" ]; then
    ANDROID_HOME="$HOME/Library/Android/sdk"
  elif [ -d "$HOME/Android/Sdk" ]; then
    ANDROID_HOME="$HOME/Android/Sdk"
  else
    echo "FAIL: ANDROID_HOME is not set and no standard Android SDK directory was found." >&2
    exit 1
  fi
fi
export ANDROID_HOME
export ANDROID_SDK_ROOT="${ANDROID_SDK_ROOT:-$ANDROID_HOME}"
exec ./android/gradlew -p android testDebugUnitTest --offline --no-daemon
