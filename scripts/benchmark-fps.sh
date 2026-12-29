#!/bin/sh
# Run from a logged-in Mac desktop with the window unobscured.
set -eu
if [ "$(uname -s)" != Darwin ]; then
  echo "The native FPS benchmark requires macOS and Metal." >&2
  exit 2
fi
cd "$(dirname "$0")/.."
case "${RENDERING:-luminous}" in luminous|technical) ;; *) exit 2 ;; esac
case "${SUITE:-all}" in
  featured)
    if [ -n "${SCENES:-}" ]; then
      echo "Use either SUITE=featured or SCENES to choose experiments." >&2
      exit 2
    fi
    SCENES=$(cargo run --quiet --release --locked --example homepage -- --featured)
    test -n "$SCENES"
    SUITE=all
    export SCENES SUITE
    ;;
  all|simulations|studies|light|benches) ;;
  *) exit 2 ;;
esac
case "${MEASURE:-display}" in display|render) ;; *) exit 2 ;; esac
case "${FULLSCREEN:-0}" in 0|1) ;; *) exit 2 ;; esac
case "${PRESENT:-0}" in 0|1) ;; *) exit 2 ;; esac
cargo build --release --locked
exec "${CARGO_TARGET_DIR:-target}/release/phaseglass" --benchmark-fps
