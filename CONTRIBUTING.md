# Contributing to Spectrifex

Thank you for wanting to help. Before opening a change:

1. `powershell -File tools/check.ps1` must pass (format, clippy without warnings, tests and
   the architecture tests).
2. One change per commit, and the application working after each one. The message says
   what changes, as a person would read it.
3. Read `ARCHITECTURE.md`: where each thing goes. Logic goes in `spectrifex-domain` (with
   tests), whatever touches the system goes behind a port, and the binary only wires.

Code, documents, commits and release notes are in English. The texts the user reads in the
app are in Spanish.

## Design rules

- **KISS**: functions under 50 lines, with early returns; no generality nobody asked for.
- **DRY**: a fact, a rule or a format is written once. A type built in more than three
  places has a `Default`.
- **SOLID**: modules with a single reason to change, small ports, implementations that
  honour the whole contract, and dependencies (paths, time, log) as parameters.
- No `unwrap()` outside tests; errors say what to do.
- `unsafe` only in `spectrifex-platform`, each block with its `// SAFETY:` line.

## Refactoring

A refactor does not change behaviour: the existing tests pass untouched, and if it is about
drawing or an output format, it is compared before and after.

## What touches the user's system

It proposes with evidence, explains, shows a preview, keeps a copy and lets the user undo.
Tests that write (registry, files) use a scratch branch or folder and leave it empty.
