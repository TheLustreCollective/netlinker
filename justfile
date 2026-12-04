set shell := ["sh", "-cue"]

# Format (or --check) every justfile.
fmt *ARGS:
    #!/usr/bin/env bash
    set -euo pipefail
    find {{ justfile_directory() }} -type d \( -name target -o -name .git \) -prune -o \
        -type f \( -name justfile -o -name '*.just' \) -print \
      | xargs -I{} just --fmt --unstable --justfile {} {{ ARGS }}

# Clippy and the tests, as CI runs them.
verify:
    cargo ci-clippy && cargo nt
