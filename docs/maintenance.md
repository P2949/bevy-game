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

`scripts/validate cache-prune` is a dry run by default.

- `cache-prune --yes` deletes only **obsolete** environment-key target directories, that is every
  `target/<key>` except the key recorded in `current-key` by the most recent qualification. The warm
  cache is kept. It refuses to run if no current key has been recorded yet.
- `cache-prune --all --yes` is an explicit **full purge** of every key, including the current one.
  The next qualification is then cold (roughly 20 minutes on 12 cores, about 33 GB of disk).

The cache is a build cache only.

### Timeouts, locking and cleanup

- Each qualification (environment-key shell, checkout hydration and all stages) runs in its own
  process group. `BEVY_CI_TIMEOUT` (default 14400 s) bounds the whole of it. On timeout, on
  `INT`/`TERM`/`HUP`, or on any other exit, the entire group (nix, cargo, rustc, ...) is killed
  *before* the CI worktree is removed and the lock is released.
- A second push waits for the per-repository lock, announces the holder on stderr and gives up after
  `BEVY_CI_LOCK_TIMEOUT` seconds (default 1800, enough for a cold run).

### Network assumptions

- `cargo deny --locked check` refreshes the advisory database on **every** run. An offline push
  therefore fails the `deny` stage; this is deliberate (a stale database must not pass silently).
- The candidate shell runs under `nix develop --ignore-environment`, which strips proxy variables
  (`http_proxy`, `https_proxy`, `no_proxy`, ...). Behind a proxy, pass them explicitly by adding `-k`
  entries to `NIX_DEVELOP_ARGS`/`nixdev` in `scripts/validate`; nothing is forwarded by default.

### Smoke tests (`BEVY_GAME_SMOKE`)

Values: `1`/`move`, `inspector`, `toggles`. Anything else exits 2 before a window is created. The
modes assert their results (forward travel, an actual `Player.speed` change, the resulting toggle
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
