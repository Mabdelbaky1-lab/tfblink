# Read by the other scripts: where Rust and Node are. A file local.sh beside Cargo.toml (not in Git) can set PATH, NODE and HEAVY for one computer.
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"; export PATH="$PATH:$HOME/.cargo/bin"
[ -f "$root/local.sh" ] && . "$root/local.sh"
NODE="${NODE:-node}"; T="$root/target"; cd "$root"
# run COMMAND: through the gate HEAVY, when there is one
run() { if [ -n "${HEAVY:-}" ]; then "$HEAVY" "$@"; else "$@"; fi; }
