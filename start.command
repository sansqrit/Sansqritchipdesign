#!/bin/sh
# Double-click on macOS to start Sansqrit Chip. The work is done in start.sh.
exec sh "$(dirname -- "$0")/start.sh" "$@"
