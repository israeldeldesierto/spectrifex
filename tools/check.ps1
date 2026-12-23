# Everything that must be green before a commit: format, lints, tests (guards included).
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot -Parent)
cargo fmt --all -- --check
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
cargo clippy --workspace --all-targets -- -D warnings
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
# Production code (not tests or examples) never unwraps nor indexes: a failure is an
# error or a log, and what may be missing is asked for with first() or get().
cargo clippy --workspace --lib --bins -- -D clippy::unwrap_used -D clippy::indexing_slicing
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
cargo test --workspace
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
# The notices that ship with the program follow Cargo.lock.
python tools/licenses.py --check
exit $LASTEXITCODE
