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
(default `~/Development/Bevy/.local-ci`). `scripts/validate cache-prune` is a dry run; add `--yes` to
delete target directories whose environment key is no longer current. The cache is a build cache only;
removing it costs one cold qualification (roughly 20 minutes on 12 cores, about 33 GB of disk).

## Deferred backlog

- Zed Debug Adapter integration for CodeLLDB (the Nix-built adapter is in the shell; Zed does not
  discover it without a store path).
- Linker comparison (LLD vs mold) and a dynamic-link CI gate by default (`BEVY_CI_DYNAMIC_BUILD=1` is opt-in).
- Automated RenderDoc replay assertions.

There is deliberately no `just`/`make` layer; the entry points are `cargo` aliases and `scripts/*`.
