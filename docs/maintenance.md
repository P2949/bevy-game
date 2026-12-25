# Maintenance

## Updating pins

- **Bevy**: change `rev` in `Cargo.toml`, run `cargo update -p bevy`, then `scripts/validate fast`.
  Bevy `main` is pre-release (0.20.0-dev); expect API churn. Only the commit in `Cargo.lock` is authoritative.
- **Toolchain**: `nix flake update rust-overlay`. The Rust version must satisfy Bevy's `rust-version`.
- **Graphics stack** (`nixpkgs-graphics`): keep it on the same release as the NixOS host so the
  shell's Vulkan loader, tools and layers match the host loader. Bump both together, then compare
  `vulkaninfo --summary` on host and in the shell (see `docs/validation-evidence.md`).
- **General tools** (`nixpkgs`): `nix flake update nixpkgs`. Changing `flake.lock` changes the CI
  environment key, so the first qualification afterwards rebuilds the CI target directory.

## CI cache

`scripts/validate cache-report` lists per-repository CI state under `$BEVY_CI_BASE`
(default `~/Development/Bevy/.local-ci`).

Two environment keys are retained, each recorded as `<key> <commit>`, written atomically under the lock:

- `protected-key`: the owner-selected baseline. Set it with `scripts/validate cache-protect REV`
  (REV must have a PASS receipt and its cache must still exist). Nothing else moves it.
- `last-pass-key`: written only after a qualification's verdict is `PASS`. A failed, killed or
  timed-out run never changes it.

`scripts/validate cache-prune` is a dry run by default.

- `cache-prune --yes` deletes every `target/<key>` except those two. It refuses, deleting nothing,
  if there is no protected key, if the metadata is malformed, or if the protected key has no cache
  directory. After a `flake.lock` or toolchain change, run `cache-protect` again for the new baseline.
- `cache-prune --all --yes` is an explicit **full purge**, including both retained keys. The next
  qualification is then cold (roughly 20 minutes on 12 cores, about 33 GB of disk).

The cache is a build cache only.

### Receipts

Each run gets its own `logs/<time>-<sha>.<random>/` directory. The receipt is written as
`receipt.partial.txt` and renamed to `receipt.txt` once it has a `verdict=` line. `stages_exit=0`
only means the stages ran cleanly; `verdict=PASS` also requires the candidate's HEAD and clean tree
to be unchanged. A directory with only a partial receipt is a run that was killed.

### Timeouts, locking and cleanup

- Each qualification (environment-key shell, checkout hydration and all stages) runs in its own
  process group. The worker reports ready once it leads that group, and only then is the
  `BEVY_CI_TIMEOUT` timer (default 14400 s, positive whole seconds, checked before anything starts)
  armed. On timeout, on `INT`/`TERM`/`HUP`, or on any other exit, the entire group (nix, cargo,
  rustc, ...) is killed *before* the CI worktree is removed and the lock is released.
- A second push waits for the per-repository lock, announces the holder on stderr (flagging metadata
  whose process is gone) and gives up after `BEVY_CI_LOCK_TIMEOUT` seconds (default 1800).

### Git LFS upgrades

`scripts/setup-local-validation` accepts only hooks byte-identical to what the installed `git-lfs`
generates. After a `git-lfs` upgrade, genuine hooks written by the older version can be refused:
check them, then remove them (or `git lfs update --force`) and rerun.

### Network assumptions

- `cargo deny --locked check` refreshes the advisory database on **every** run. An offline push
  therefore fails the `deny` stage; this is deliberate (a stale database must not pass silently).
- The candidate shell runs under `nix develop --ignore-environment`, which strips proxy variables
  (`http_proxy`, `https_proxy`, `no_proxy`, ...). Behind a proxy, pass them explicitly by adding `-k`
  entries to `NIX_DEVELOP_ARGS`/`nixdev` in `scripts/validate`; nothing is forwarded by default.

### Smoke tests (`BEVY_GAME_SMOKE`)

Values: `1`/`move`, `inspector`, `toggles`. Anything else exits 2 before a window is created.
`BEVY_GAME_SMOKE_KEEP` keeps a passing app running only when it is exactly `1`. The `move` mode
holds W for 0.75 s of simulation time and compares travel with `speed * time`, and looks for the
entity Space itself spawns. The
modes assert their results (travel, an actual `Player.speed` change, the resulting toggle
state) and exit non-zero on failure. They inject *synthetic in-app* input: this does not prove the OS
keyboard path, and "audio cue triggered" is not "audible". The `inspector` mode clicks a fixed point
(1188, 284) valid for the default 1280x800 window and this Bevy pin; treat a failure on another layout
as a coordinate mismatch first.

## Deferred backlog

- Zed Debug Adapter integration for CodeLLDB (the Nix-built adapter is in the shell; Zed does not
  discover it without a store path).
- Linker comparison (LLD vs mold) and a dynamic-link CI gate by default (`BEVY_CI_DYNAMIC_BUILD=1` is opt-in).
- Automated RenderDoc replay assertions.

There is deliberately no `just`/`make` layer; the entry points are `cargo` aliases and `scripts/*`.

## Zed, direnv and debugging notes (from post-activation checks)

- **rust-analyzer and rustfmt start through `direnv exec .`** (`.zed/settings.json`), so they use the
  locked toolchain however Zed was launched. Zed's own environment is not enough: it replaces `PATH`
  with the login-shell `PATH` at startup, and with Zed 1.32.0 a launch from a dev-shell terminal still
  left rust-analyzer without the Rust tools. It then fell back to a downloaded binary
  ("Failed to load workspaces", `rustfmt` not found).
- **Allow the `.envrc` before opening the project in Zed**; `direnv exec` refuses an unallowed one.
  Verify the server with `readlink /proc/$(pgrep -x rust-analyzer)/exe`: it must be a
  `/nix/store/...rust-analyzer-preview-...` path.
- `.zed/settings.json` passes `--locked` through `cargo.extraArgs` only. rust-analyzer's check command
  inherits it, and repeating it in `check.extraArgs` makes `cargo check` fail to start.
- rust-analyzer and CI use separate target directories (`<checkout>/target` vs
  `.local-ci/.../target/<env-key>`), so they do not contend for the same lock.
- `gdb` prints an "auto-load safe path" notice for `libstdc++` pretty printers; it is harmless. Do not
  add `set auto-load safe-path /`.
- `BEVY_GAME_SMOKE` runs exit 0 on a pass and 1 on a failure. The test of the failing exit needs a display, so
  it is ignored by default: `cargo test --features dev -- --ignored`, preferably on a throwaway compositor.
- Exiting within the first few frames can segfault (seen 1 run in 6): a background thread is still compiling
  pipelines, inside the Vulkan validation layer, while the app tears down.
- A debugger starts the binary without Cargo, so Bevy looks for `assets/` beside the executable and
  finds nothing. `.zed/debug.json` therefore launches through `/usr/bin/env BEVY_ASSET_ROOT=...`. Do not
  use its `env` key: GDB's debug adapter then clears the whole environment, including `WAYLAND_DISPLAY`.
- CodeLLDB: the Nix adapter is on the shell PATH as `codelldb` and answers DAP `initialize`. Zed's
  integration is unverified; a candidate is `"dap": {"CodeLLDB": {"binary": "codelldb"}}`.
- `perf stat` works for user-space counters only (`perf_event_paranoid=2`); system-wide and kernel
  counters need a deliberate sysctl change, which this setup does not make.
- MangoHud (0.8.3 and 0.8.4) crashes the game at exit on Wayland, both through the `mangohud` wrapper and
  through `MANGOHUD=1` (the layer alone); X11 passes. It is a MangoHud teardown bug that `vkcube` also hits
  (see `docs/validation-evidence.md`). Leave MangoHud off for Wayland runs.
