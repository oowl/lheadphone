#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/../packaging/arch"
makepkg -f
