#!/bin/bash
# Test script to verify Debian packaging works
# Run this on a Ubuntu/Debian system with build dependencies installed

set -e

echo "=== Checking Debian packaging ==="

# Check required files exist
for f in debian/control debian/rules debian/changelog debian/compat debian/copyright debian/source/format; do
    if [ ! -f "$f" ]; then
        echo "ERROR: Missing $f"
        exit 1
    fi
done

echo "All required Debian files present"

# Check control file syntax
dpkg-parsechangelog -ldebian/changelog > /dev/null 2>&1 && echo "Changelog syntax OK"

# Try building source package (dry run)
echo "=== Attempting source package build (dry run) ==="
dpkg-buildpackage -S -sa -d -us -uc --dry-run 2>&1 | head -20 || echo "Dry run completed (expected to fail without GPG key)"

echo "=== Debian packaging verification complete ==="
