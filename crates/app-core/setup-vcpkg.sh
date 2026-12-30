#!/usr/bin/env bash
# Installs the C/C++ libraries listed in vcpkg/packages.txt (macOS/Linux).
#
# Usage: ./setup-vcpkg.sh [triplet]

set -e

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
CYAN='\033[0;36m'
NC='\033[0m' # No Color

PROJECT_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"

# Ports to install, without comments and blank lines
PACKAGES=()
while read -r PACKAGE || [ -n "$PACKAGE" ]; do
    PACKAGE="${PACKAGE%%#*}"
    PACKAGE="${PACKAGE//[[:space:]]/}"
    [ -n "$PACKAGE" ] && PACKAGES+=("$PACKAGE")
done < "$PROJECT_ROOT/vcpkg/packages.txt"

if [ "${#PACKAGES[@]}" -eq 0 ]; then
    echo -e "${GREEN}No libraries are listed in vcpkg/packages.txt; nothing to install.${NC}"
    exit 0
fi

# Default values (GitHub Actions runners provide VCPKG_INSTALLATION_ROOT)
VCPKG_ROOT="${VCPKG_ROOT:-${VCPKG_INSTALLATION_ROOT:-}}"
TRIPLET="${1:-}"

# Detect OS and architecture for triplet
if [ -z "$TRIPLET" ]; then
    OS_TYPE=$(uname -s)
    ARCH=$(uname -m)

    case "$OS_TYPE" in
        Darwin)
            if [ "$ARCH" = "arm64" ]; then
                TRIPLET="arm64-osx"
            else
                TRIPLET="x64-osx"
            fi
            ;;
        Linux)
            if [ "$ARCH" = "aarch64" ]; then
                TRIPLET="arm64-linux"
            else
                TRIPLET="x64-linux"
            fi
            ;;
        *)
            echo -e "${RED}ERROR: Unsupported OS: $OS_TYPE${NC}"
            exit 1
            ;;
    esac
fi

echo -e "${CYAN}=== vcpkg Setup ===${NC}"
echo ""

# Check if vcpkg is installed
if [ -z "$VCPKG_ROOT" ]; then
    echo -e "${RED}ERROR: VCPKG_ROOT environment variable is not set${NC}"
    echo -e "${YELLOW}Please install vcpkg and set VCPKG_ROOT:${NC}"
    echo -e "${YELLOW}  1. git clone https://github.com/Microsoft/vcpkg.git${NC}"
    echo -e "${YELLOW}  2. cd vcpkg && ./bootstrap-vcpkg.sh${NC}"
    echo -e "${YELLOW}  3. export VCPKG_ROOT=\$(pwd)${NC}"
    echo -e "${YELLOW}  4. Add 'export VCPKG_ROOT=/path/to/vcpkg' to ~/.bashrc or ~/.zshrc${NC}"
    exit 1
fi

VCPKG_EXE="$VCPKG_ROOT/vcpkg"
if [ ! -f "$VCPKG_EXE" ]; then
    echo -e "${RED}ERROR: vcpkg executable not found at $VCPKG_EXE${NC}"
    echo -e "${YELLOW}Please run bootstrap-vcpkg.sh first:${NC}"
    echo -e "${YELLOW}  cd $VCPKG_ROOT && ./bootstrap-vcpkg.sh${NC}"
    exit 1
fi

echo -e "${GREEN}Found vcpkg at: $VCPKG_EXE${NC}"
echo -e "${GREEN}Using triplet: $TRIPLET${NC}"
echo ""

# The `vcpkg` crate reads only $VCPKG_ROOT/installed, so use classic mode.
"$VCPKG_EXE" install --classic \
    --vcpkg-root="$VCPKG_ROOT" \
    --triplet="$TRIPLET" \
    --overlay-triplets="$PROJECT_ROOT/vcpkg/triplets" \
    "${PACKAGES[@]}"

# Pass the settings on to later steps in GitHub Actions
if [ -n "${GITHUB_ENV:-}" ]; then
    echo "VCPKG_ROOT=$VCPKG_ROOT" >> "$GITHUB_ENV"
    echo "VCPKGRS_TRIPLET=$TRIPLET" >> "$GITHUB_ENV"
fi

echo ""
echo -e "${CYAN}=== Setup Complete ===${NC}"
echo -e "${YELLOW}Set these variables in the shell that builds the app:${NC}"
echo -e "${YELLOW}  export VCPKG_ROOT=$VCPKG_ROOT${NC}"
echo -e "${YELLOW}  export VCPKGRS_TRIPLET=$TRIPLET${NC}"
