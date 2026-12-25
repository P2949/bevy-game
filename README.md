# bevy-game

A long-lived 3D game that also teaches the newest Bevy APIs. It tracks **Bevy `main` at an exact
pinned revision** (see `Cargo.toml`), on the **latest stable Rust** fixed by `flake.lock`. The
repository is self-contained: its own flake, toolchain, native dependencies, Cargo configuration,
editor settings, assets, tests and local validation. It is *not* an input of the NixOS
configuration.

## Quick start

```console
git clone <this repo> ~/Development/Bevy/bevy-game && cd ~/Development/Bevy/bevy-game
direnv allow          # once, after reviewing .envrc (`use flake`)
# or, without direnv:
nix develop           # ordinary interactive shell

scripts/setup-local-validation   # install repo-local hooks + Git LFS filters (idempotent)
git lfs pull                     # hydrate assets if cloned without LFS
```

## Cargo commands

| Intent | Command |
| --- | --- |
| Everyday fast iteration (dynamic Bevy + dev tools) | `cargo dev` = `cargo run --locked --features dev,fast-link` |
| Static dev (debugger, diagnostics, capture) | `cargo dev-static` = `cargo run --locked --features dev` |
| Static dev build only | `cargo dev-build` |
| Release | `cargo rel` = `cargo build --locked --release` |
| Profiling (release + symbols) | `cargo prof` = `cargo build --locked --profile profiling` |
| Tests (static, headless) | `cargo nextest run --locked` and `cargo test --locked --doc` |

Cargo features are additive: `dev` and `fast-link` must not be enabled for release/profiling
builds, and `--all-features` is never used. A dynamic game must be started through Cargo
(`cargo dev`), which sets the runtime library path; do not launch `target/debug/bevy-game`
directly when it was built with `fast-link`. Static builds are "static relative to
`libbevy_dylib`", not fully static ELF files.

Runtime libraries (Wayland, xkbcommon, X11, ALSA, udev, Vulkan loader) are found through an
RPATH the Nix shell adds via `CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS`; there is no
`LD_LIBRARY_PATH`. That variable overrides the rustflags in `.cargo/config.toml` (which keep
the Clang+LLD intent explicit for a bare `cargo`).

## Controls and dev tools

WASD/arrows move the beacon, Space plays a sound. With `--features dev`: **F12** inspector
(select an entity; `Player.speed` is a registered reflected value), **F1** gizmos, **F3** UI
debug outlines, **F4** FPS/frame-time overlay. Editing `assets/textures/ground.png` while the
game runs reloads it live (asset hot reload, not Rust hot reload).
`cargo run --locked --example bsn_scene` shows the experimental BSN scene syntax in isolation.

## Pinned upstream and the study clone

* Dependency: git `rev` in `Cargo.toml`, locked in `Cargo.lock`. No path override.
* Study clone: `~/Development/Bevy/bevy` (separate; browse `examples/`, never a dependency).
  Keep it at the pinned SHA: `git -C ~/Development/Bevy/bevy checkout <rev>`. Use a separate
  branch there for experiments.

## Editor (Zed)

Global Zed settings are owned by NixOS Home Manager and are **read-only**; change them
declaratively in the NixOS configuration. Project settings live in `.zed/` and are writable and
tracked. Extension IDs (installed by Home Manager): `nix`, `toml`, `wgsl-wesl` (WGSL support is
best-effort; validate shaders through Bevy). Zed uses the project's direnv environment. If a
GUI launch does not inherit it, use `direnv exec . zeditor .` or `nix develop --command zeditor .`
(the binary may be named `zed`). Trust prompts are answered per project; no blanket trust.
AI is disabled globally; Rust toolchain/rust-analyzer come only from the Nix shell.

## Debugging

GDB on the static dev build is the supported baseline (`.zed/debug.json`, or
`BEVY_ASSET_ROOT="$PWD" gdb target/debug/bevy-game` from a terminal; without the variable no asset loads). CodeLLDB status is recorded in `docs/validation-evidence.md`. Pausing at a
breakpoint stalls rendering and the window; that is expected.

## Graphics

`flake.nix` uses a separate `nixpkgs-graphics` input pinned to the stable package set that supplies
the host's Vulkan loader/tools, so the shell's loader, validation layers and RenderDoc are not
skewed from the host. It is a tooling compatibility boundary, not a driver pin: the host's
RADV ICD is always used. Provenance and loader diagnostics: `docs/validation-evidence.md`.

* Native Wayland is the normal path. Validation layers are opt-in per invocation:
  `scripts/vk-validate cargo dev-static`.
* **RenderDoc runs under XWayland, separately from native Wayland** (upstream Wayland capture
  limitations): `scripts/capture` builds the static dev binary and runs
  `env -u WAYLAND_DISPLAY -u WAYLAND_SOCKET XDG_SESSION_TYPE=x11 renderdoccmd capture ...`;
  replay with `env -u WAYLAND_DISPLAY -u WAYLAND_SOCKET QT_QPA_PLATFORM=xcb qrenderdoc capture.rdc`.
  Captures (`*.rdc`) are never committed.

## Local validation, pre-push and the CI cache

`.githooks/pre-push` runs on every non-deletion push: it buffers Git's ref stream byte-for-byte,
validates **the exact commits being pushed** (not the working tree) from a detached checkout
using that commit's own locked flake, and only then runs `git lfs pre-push` with identical
arguments and stdin. There is no skip switch; `GIT_LFS_SKIP_PUSH` is never used. No GitHub
Actions, hosted CI or remote builders are used. The hook is a workflow guard, not a security
boundary (`--no-verify` and edited hooks bypass it).

* Full gate: fmt, LFS policy, feature graph (wayland+x11 present, no dylib in release),
  `cargo check` (default, dev, dev+fast-link, release), Clippy `-D warnings` (default, dev),
  nextest and doctests (default, dev), `cargo deny`. Set `BEVY_CI_DYNAMIC_BUILD=1` for the full
  dynamic-link build (initial setup and engine updates).
* `scripts/validate fast` is quick feedback on the working tree only; `scripts/validate full [REV]`
  qualifies one commit exactly as a push would.
* Persistent build cache: `~/Development/Bevy/.local-ci/<repo>-<hash>/target/<environment-key>`,
  keyed by toolchain/linker/native-library identity and `flake.lock`, never by commit. A
  per-repository `flock` serialises runs. Inspect: `scripts/validate cache-report`; prune
  (obsolete environment keys only; `--all` is a full purge): `scripts/validate cache-prune --yes`.
* Qualification logs live under `.local-ci/<repo>-<hash>/logs/`; they are evidence, not a pass for
  the next push.
* LFS: `.blend`, `.glb`, `.ogg`, `.wav`, `.flac`, `.png`, `.ktx2` go through Git LFS
  (`.gitattributes`). Text sources stay ordinary Git.
* Tests for the hook itself: `scripts/test-hooks` (disposable repositories and local LFS store).

## Assets

`asset-source/` holds authoring sources (`.blend`, scripts); `assets/` holds exports. Regenerate
the beacon with `blender --background --python asset-source/blender/make_beacon.py`. Sources and
licences: `docs/asset-licenses.md`.

## Updating Bevy (weekly, or when an interesting feature lands)

See `docs/maintenance.md`.

## Licence

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT)
at your option. Unless you explicitly state otherwise, any contribution intentionally submitted for
inclusion in this work, as defined in the Apache-2.0 licence, shall be dual licensed as above, without
any additional terms or conditions. Assets are CC0 (see `docs/asset-licenses.md`).
