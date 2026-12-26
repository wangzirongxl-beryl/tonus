#!/bin/sh
set -eu

python3 scripts/check_desktop_contracts.py

if command -v dotnet >/dev/null 2>&1; then
  dotnet test bindings/dotnet/Tonus.Core.Tests/Tonus.Core.Tests.csproj -c Release
fi

if command -v pkg-config >/dev/null 2>&1 && pkg-config --exists libpipewire-0.3 gtk4 libadwaita-1; then
  cargo check --manifest-path linux/Cargo.toml
fi
