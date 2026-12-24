# Spectrifex architecture

Created on 2026-11-29 with the Fexarium architecture (the one of Luminifex and Purifex): a pure, testable core, the system behind ports, a binary that only wires, and a compiler plus guards that keep the rules from being broken.

## The crates

| Crate | Is | Contains | Must not |
|---|---|---|---|
| `spectrifex-domain` | The **what** | Pure data and rules, the texts, the reports (`to_text`, `to_json`), the **ports** (traits) and the log | Windows, disk, network, threads, clock |
| `spectrifex-platform` | The **how** on Windows | Adapters that implement the ports. What decodes bytes of the system is portable code with tests | Know the application |
| `spectrifex-ffmpeg-sys` | The raw FFmpeg API | `bindings.rs`, generated with `tools/gen_bindings.ps1` and committed, so building needs no clang | Only `spectrifex-platform` may depend on it. The guards do not apply the line limit or the `unsafe` rule to `bindings.rs` |
| `spectrifex-app` | The **when** | The services and the commands (`Command`), against ports only; tested with fakes | Windows, the platform |
| `spectrifex-ui` | The **look** | Turns the model into a draw list of fexarium-kit, and clicks into actions | The system |
| `spectrifex` (binary) | The **composition root** | Creates the real adapters, hands them to `app`, prints or draws | Logic |

```
              spectrifex (binary)
          /       |        |        \
spectrifex-app    |   spectrifex-ui  spectrifex-platform
          \       |        |        /
              spectrifex-domain
```

The arrows only go down. `app` and `platform` do not see each other.

## Rules

1. Whatever touches hardware, disk, network, clock or window goes behind a port of `domain`, named after what is needed (`Clock`), not after how it is done. The real adapter lives in `platform`.
2. The recipe for a new feature: rules in `domain` with tests → port → service in `app` with a fake → adapter in `platform` (measured on the real machine) → output or view → wiring in the binary.
3. Guards (`crates/spectrifex-domain/tests/`): `architecture.rs` checks allowed dependencies per crate, no source over 250 lines (1000 in `tests.rs`), no `println!` except the listed exceptions with their reason, and `unsafe` only in `platform`. `style.rs` checks that production code has no `else` and that `mut` only appears in `platform`, with its `// MUT:` reason. Clippy denies `unwrap()` and indexing.
4. Errors: `Result<_, String>` through the ports; what the user must know goes to the output of the command; the rest to `log_info!`/`log_warn!`/`log_error!`.
5. Portable: the `windows` crate only in `platform`; outside Windows the binary says it has no adapters yet.

## Where each thing goes

| I want to… | It goes in |
|---|---|
| A decision rule | `domain`, a pure function with tests |
| A type that crosses layers (report, event, port) | `domain` |
| Read the command line | `app::command` |
| Read a device, a file, the system | `platform`, behind a port |
| Coordinate several things with state | a service in `app` |
| Create a real object and hand it to another | the binary |

## Status

- [x] Skeleton, guards, log, and reading the command line.
- [x] FFmpeg pinned (`tools/ffmpeg.lock`), built with only what a player needs (`tools/build_ffmpeg.sh`), its bindings and a probe that lists the tracks of a file (`examples/probe_open.rs`).
- [x] Probes for decoding on the GPU and presenting (`examples/probe_hwdecode.rs`, `examples/probe_present.rs`).
- [x] `register` and `unregister`: Spectrifex offered for video files, chosen by the user in Settings.
- [x] Install contract (`fexarium.json`, its guard, the zip of a release and its check) and `--version`.
- [x] The domain of the player: time and tracks, states, frame sync, fitting the picture, colours, shortcuts, speed, written time, volume, texts and the ports, with their fakes in `spectrifex-app`.
- [x] The playback service and `Core` (with its `Rig`), the console commands, and settings and log in the data folder.
- [x] The engine: FFmpeg demux and decoding (D3D11VA with a software fallback), WASAPI audio, exact seeking and frame sync.
- [x] The window: a present thread on a flip model swapchain, window buttons and a control card that float over the video, drawn with fexarium-kit, keys, drag and drop and the open dialog.
- [x] The screen stays on while playing, other speeds keep the pitch, turned and interlaced video, a change of sound card and a lost graphics device.
