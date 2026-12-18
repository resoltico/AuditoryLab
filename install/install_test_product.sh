#!/bin/bash
# SPDX-License-Identifier: AGPL-3.0-only
set -euo pipefail

case "$1" in
    smoke)
        # Export opens no audio device; every path belongs to the fixture.
        printf "schema_version=5\n[timing]\nduration_seconds=0.000125\nfade_seconds=0\n[sound]\ncomponent=[]\n[document]\nid='00000000-0000-4000-8000-000000000001'\n" > "$HOME/one-frame.toml"
        "$2" export --file "$HOME/one-frame.toml" --sample-rate 8000 --output "$HOME/one-frame.wav" > "$HOME/cli-smoke"
        test -s "$HOME/one-frame.wav"
        riff_signature=$(head -c 4 "$HOME/one-frame.wav")
        test "$riff_signature" = RIFF
        ;;
    macos-compatibility)
        :
        ;;
    *)
        printf 'Unknown product installer fixture: %s\n' "$1" >&2
        exit 2
        ;;
esac
