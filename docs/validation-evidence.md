# Validation evidence

One row per check: `commit | command | session | status | receipt/log`.
Status is one of PASS, FAIL, BLOCKED, NOT RUN (manual), NOT RUN, OWNER-ACCEPTED EXCEPTION.
Nothing below is PASS unless the receipt or log shows it. Receipts and logs were copied to
`~/Development/Bevy/evidence-2026-12-21/` (outside this repository; `E/` below). Short SHAs:
game `bd5bfcd` = Phase A final source; NixosConf `98538db` = feature head, `8e43fa1` = exact merge
commit on `main`, `81aecdf` = local-only deploy commit (research branch + the two Bevy commits).

Sessions: **headless sway** = isolated sway with its own `XDG_RUNTIME_DIR` and XWayland `:1`
(no input is ever sent to the live Hyprland seat); **live Hyprland (observe only)** = read-only
inspection; **shell** = plain terminal; **nix sandbox** = `scripts/validate`.

## Phase A: defects and regression tests (game repo)

| Commit | Command | Session | Status | Receipt / log |
|---|---|---|---|---|
| bd5bfcd | `scripts/test-hooks feature-graph` (cargo-tree failure, forbidden `bevy_dylib`, missing x11, 25/25 large-output positives) | shell | PASS (8 checks) | `E/logs/hooks-run4-suite.log` |
| bd5bfcd | `scripts/test-hooks timeout` (`BEVY_CI_TIMEOUT=20`: group killed, no survivor, lock free, checkout removed, next run OK) | shell | PASS (7 checks) | `E/logs/hooks-rerun-warm-timeout-lfs.log` |
| bd5bfcd | `scripts/test-hooks cache-prune` (obsolete-only, dry run, `--all`, unknown arg) | shell | PASS (9 checks) | `E/logs/hooks-run4-suite.log` |
| bd5bfcd | `scripts/test-hooks interrupt` (real `wait` status, no survivor, remote ref absent) | shell | PASS (7 checks) | `E/logs/hooks-run4-suite.log` |
| bd5bfcd | `scripts/test-hooks concurrent` (exactly the two commits' receipts, exit=0, no overlap) | shell | PASS | `E/logs/hooks-run4-suite.log` |
| bd5bfcd | `scripts/test-hooks setup` (exact LFS hook exempt; custom/chaining/commented hooks refused) | shell | PASS (12 checks) | `E/logs/hooks-run4-suite.log` |
| bd5bfcd | `scripts/test-hooks lfs-asset-change` (asset changed while another commit is checked out) | shell | PASS (5 checks) | `E/logs/hooks-rerun-warm-timeout-lfs.log` |
| b0a06b1 | `scripts/test-hooks harness` (unknown scenario exits 2, nothing built) | shell | PASS (3 checks) | `E/logs/hooks-final-clean-suite.log` |
| b0a06b1 | `scripts/test-hooks` (all 23 scenarios, one run) | shell | PASS: 103 checks, 0 failures, `suite exit 0`. (An earlier run at `bd5bfcd` had warm/timeout/lfs-asset-change fail once because `cargo deny` could not resolve github.com during a transient DNS outage, fail-closed by design; they passed on re-run, `E/logs/hooks-run4-suite.log`) | `E/logs/hooks-final-clean-suite.log`, `hooks-final-clean-results.tsv` |
| bd5bfcd | `BEVY_GAME_SMOKE=bogus bevy-game` and integration test `smoke_env` | shell | PASS (exit 2 before any window) | `cargo nextest run --features dev` (10 tests) |
| bd5bfcd | `BEVY_GAME_SMOKE=1` (asserts forward travel > 0.5 and an `AudioPlayer` was spawned) | headless sway | PASS (dz=-3.89) | `E/logs/smoke-1.log` |
| bd5bfcd | `BEVY_GAME_SMOKE=toggles` (asserts ui=on, gizmos=off, fps=off, graph=off) | headless sway | PASS | `E/logs/smoke-toggles.log`, `E/screens/tog_final.png` |
| bd5bfcd | `BEVY_GAME_SMOKE=inspector` (asserts `Player.speed` changed 4 -> 94; coordinate-based, 1280x800 only) | headless sway | PASS (workstation-specific coordinates) | `E/logs/smoke-i.log` (see `smoke-*.log`) |
| bd5bfcd | `git ls-files target` is empty | shell | PASS | 0 files |

## Phase B: qualification

| Commit | Command | Session | Status | Receipt / log |
|---|---|---|---|---|
| bd5bfcd | `BEVY_CI_DYNAMIC_BUILD=1 scripts/validate full bd5bfcd` | nix sandbox | PASS; `build-dynamic` PASS in 297.8 s; all 15 stages PASS | `E/receipts/game-dynamic-full-bd5bfcd/` |
| 98538db | `./scripts/validate affected` (NixosConf feature commit) | nix sandbox | PASS | `E/receipts/nixosconf/98538db…/affected.json`, `E/logs/aff3.log` |
| 8e43fa1 | `./scripts/validate full` (exact local merge commit vs `origin/main` d7bc13e; delta vs first parent = 6 files, 155 insertions) | nix sandbox | PASS | `E/receipts/nixosconf/8e43fa1…/full.json`, `E/logs/full1.log` |
| 8e43fa1 | `git push origin 8e43fa1:refs/heads/main` after confirming `origin/main` unmoved | shell | PASS (`d7bc13e..8e43fa1`) | git output |
| 81aecdf | `./scripts/validate fast` + `desktop-evaluation` check on the deploy commit | nix sandbox | PASS (fast 242.7 s). **`affected`/`full` were not run on this local-only commit** | session log |
| 81aecdf | `nix store diff-closures` current generation -> candidate | shell | PASS: only Zed, RenderDoc, Audacity (+deps) and three mount units change; no kernel, Mesa, Stutter or glibc-system change | `E/logs/closure-diff-gen168-to-169.txt` |

**Deviation, on purpose.** The running system is built from `feat/stutter-cyberpunk-research`
(`2800cff`), which is 164 commits ahead of `main`. Activating `main` plus Bevy would have rolled the
machine back off the Stutter research configuration. The activated commit is therefore
`81aecdf` = `2800cff` + the two Bevy commits (local branch `deploy/bevy-on-research`, not pushed).
A separate session also holds an unpushed local `main` (26.11 merge, `c33dcef`) with its own pending
switch; this work did not touch it, and `origin/main` now needs that branch merged with `8e43fa1`.

## Phase C: persistence and activation

| Commit | Command | Session | Status | Receipt / log |
|---|---|---|---|---|
| 81aecdf | Copy `~/.cargo/{registry,git}` to `/persist/home/p2949/.cargo/` (`cp -a --no-clobber`, then `chmod 0700`); `diff -rq` empty | shell | PASS (794 MB + 310 MB) | `E/logs/rollback.txt` |
| 81aecdf | `sudo nixos-rebuild switch --flake .#desktop` -> generation 169 (rollback: generation 168, `/nix/store/nb41nrbd…`) | shell | PASS | `E/logs/nixos-switch-gen169.log` |
| 81aecdf | `findmnt` / `stat`: `~/.cargo/registry`, `~/.cargo/git`, `~/.local/share/zed` are bind mounts from `/@persist/home/p2949/...`, `p2949:users`, mode 0700 | shell | PASS | transcript; units `home-p2949-.cargo-{git,registry}.mount`, `home-p2949-.local-share-zed.mount` |
| 81aecdf | `~/.cargo` (0700, not a mount) and `~/.config/zed` (not a mount) are not persisted whole; `~/.config/zed/settings.json` is a read-only store symlink | shell | PASS | transcript |
| 81aecdf | Sentinel written through `~/.cargo/registry` visible in `/persist/.../registry`, then removed | shell | PASS | transcript |
| 81aecdf | Survival across a real reboot / root reset | n/a | NOT RUN (reboot): not required by the goal; a human-initiated reboot is the remaining step | resume note below |

## Phase D: post-activation checks

| Commit | Command | Session | Status | Receipt / log |
|---|---|---|---|---|
| bd5bfcd | `blender -b asset-source/blender/beacon.blend --python export` on a copy | shell (copy) | PASS: output byte-identical to the committed `beacon.glb` (sha256 `ec929809…`) | transcript |
| bd5bfcd | `ffmpeg` ogg -> wav -> ogg on a copy | shell (copy) | PASS (vorbis 44.1 kHz mono; 0.500 s -> 0.497 s) | transcript |
| bd5bfcd | Audacity opens `blip.ogg` | headless sway | NOT RUN (manual): process starts and writes its config and plug-in registry, but no window was observed within 30 s | transcript |
| bd5bfcd | Zed 1.22.0 under direnv: running `rust-analyzer` executable | headless sway (isolated HOME) | PASS: `/nix/store/pskqafbm…-rust-analyzer-preview-1.100.1/bin/rust-analyzer` (exe), launched via the Nix shell; the environment carries `CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS` (with the RUNPATH), `..._LINKER`, `RUST_SRC_PATH`; no `LD_LIBRARY_PATH`, `VK_*` | `E/diagnostics/rust-analyzer-env-excerpt.txt`, `E/logs/zed-headless.log` |
| bd5bfcd | Same, with `.envrc` NOT allowed | headless sway | FAIL (finding): Zed silently downloads its own rust-analyzer and ignores the toolchain. Documented in `docs/maintenance.md`; allow the `.envrc` first | transcript |
| bd5bfcd | Zed's rust-analyzer `cargo check` | headless sway | FAIL, then fixed: `--locked` was in both `cargo.extraArgs` and `check.extraArgs` ("`--locked` cannot be used multiple times"), so flycheck never started. `.zed/settings.json` fixed; re-run showed no warning and 2 errors for the probe line | `E/logs/zed-headless.log`, `E/screens/zed4.png`, `zed7.png` |
| bd5bfcd | Zed extensions auto-install (nix, toml, wgsl-wesl) | headless sway | PASS (installed; `html` also present as a dependency) | transcript |
| bd5bfcd | Zed RA target vs CI target while both build | headless sway + nix sandbox | PASS: Zed uses `<worktree>/target` (`CARGO_TARGET_DIR` unset); CI uses `.local-ci/.../target/6daabe430ed83b09`; `scripts/validate full` completed with Zed's rust-analyzer building at the same time | `E/receipts/game-full-during-zed-bd5bfcd/` |
| bd5bfcd | Zed trust dialog, format-on-save, inlay hints | manual | NOT RUN (manual): the trust dialog was bypassed with `session.trust_all_worktrees` in an isolated HOME only | n/a |
| bd5bfcd | Terminal `gdb` on the windowed binary: breakpoint in `step_position`, `bt`, `info args` | headless sway | PASS (hit on thread "Compute Task Pool") | `E/logs/gdb-windowed.log` |
| bd5bfcd | GDB from the Zed GUI (`.zed/debug.json`) | manual | NOT RUN (manual) | n/a |
| bd5bfcd | `codelldb` found on the project PATH; DAP `initialize` over TCP | shell | PASS: `success:true`, no nix-ld, no store path | `E/logs/codelldb.out` |
| bd5bfcd | CodeLLDB debugging from Zed | manual | OWNER-ACCEPTED EXCEPTION for CodeLLDB GUI discovery (optional item). NOT RUN (manual). Candidate setting `"dap": {"CodeLLDB": {"binary": "codelldb"}}`, unverified, so not added | n/a |
| bd5bfcd | `scripts/capture` under XWayland, held PrintScreen (2 s; 0.6 s was too short) | headless sway | PASS: `bevy-game_frame1746.rdc`, 21.6 MB, RADV, no validation layer | `E/diagnostics/` |
| bd5bfcd | Replay via qrenderdoc's `renderdoc` Python API | headless sway | PASS with a caveat: driver Vulkan, `degraded=false`, 329 actions, 14 textures, 163 buffers, **0 replay debug messages**. No Vulkan validation layer was active at capture, so this is not evidence of zero validation errors | `E/diagnostics/rd-diag.json` |
| bd5bfcd | `perf stat -e task-clock,cycles,instructions -- true` | shell | PASS for user-space counters (`perf_event_paranoid=2`) | `E/logs/perf-stat.txt` |
| bd5bfcd | `perf stat -a -e cycles` and `cycles:k` | shell | OWNER-ACCEPTED EXCEPTION (optional item; still not passing). BLOCKED: "Access to performance monitoring and observability operations is limited." (verbatim in log); sysctls not changed | `E/logs/perf-stat.txt` |
| bd5bfcd | `mangohud --version` | shell | PASS (0.8.3) | transcript |
| bd5bfcd | `mangohud target/debug/bevy-game` | headless sway, Wayland and X11 | FAIL: the wrapper (LD_PRELOAD shim) segfaults the game ("dumped core"); not investigated further. Without MangoHud the game exits 0 | `E/logs/mangohud-run.log`, `mh-x11.log` |
| bd5bfcd | `MANGOHUD=1` Vulkan layer only (no wrapper) | headless sway, X11 | game exit 0, MangoHud initialised; overlay and CSV log not verified | `E/logs/mh-layer.log`, `mh-gdb.log` |
| bd5bfcd | `LD_PRELOAD=libMangoHud_shim.so` only (no `MANGOHUD=1`) | headless sway, X11 | PASS: game exit 0, so the shim alone does not crash; the wrapper crash needs the wrapper's extra env (MANGOHUD=1, XDG_DATA_DIRS); root cause not isolated | `E/logs/mh-shim.log` |
| b2e8761 | `MANGOHUD=1 MANGOHUD_CONFIG=fps,frametime,cpu_stats` game with `BEVY_GAME_SMOKE=toggles BEVY_GAME_SMOKE_KEEP=1`, grim screenshot mid-run | headless sway, X11 (not the live seat) | PASS (layer route): overlay renders (GPU/CPU/VULKAN, 62 FPS, frametime graph). The `mangohud` wrapper command itself stays FAIL above | `E/logs/mh-overlay.png`, `E/logs/mh-layer2.log` |
| b2e8761 | `BEVY_CI_DYNAMIC_BUILD=1 ./scripts/validate full b2e8761` | terminal | PASS (build-dynamic 3.7 s, cached) | `E/receipts/game-dynamic-full-b2e8761/` |
| b2e8761 | `git push` pre-push gate (`validate push-gate`) | terminal | PASS (`faacf56..b2e8761`) | `E/receipts/game-push-gate-b2e8761/` |
| NixosConf 81aecdf (deploy branch) | `./scripts/validate affected` | terminal | PASS (exit 0); the deployed generation 169 is this commit, not merge 8e43fa1 (documented deviation) | `E/receipts/nixosconf/81aecdf/affected.json` |
| n/a | Zed 1.22.0 (unstable) rather than 1.25.3 (stable) | n/a | OWNER-ACCEPTED EXCEPTION (the plan states it) | PLAN.md section 1 |

## Closeout (2026-12-22)

Booted generation during these checks: 167 (26.05). Generation 169 (`81aecdf`) is the boot default and
has not been booted yet. "headless" means an isolated headless sway, never the live seat.

| commit | generation | session | command | status | receipt/log |
|---|---|---|---|---|---|
| NixosConf 1722f5c | 167 booted | terminal, build-only | `./scripts/validate full` (no switch) | PASS | `E/receipts/nixosconf/1722f5c/full.json` |
| NixosConf 1722f5c | n/a | terminal | Vulkan loader/ICD/layer provenance, 26.11 vs 26.05 vs devShell | RECORDED | `E/vulkan-provenance-2026-12-22.md` |
| NixosConf 1722f5c | n/a | terminal | game devShell `vulkaninfo` against the 26.11 RADV ICD | FAIL: needs `GLIBC_2.44`, devShell has 2.42; no drivers found. Resolve before activating 26.11 | same |
| NixosConf 81aecdf | 167 booted (169 is the boot default) | terminal, build-only | `./scripts/validate full` (run after activation, not before) | PASS | `E/receipts/nixosconf/81aecdf/full.json` |
| NixosConf 81aecdf | 169 | terminal | backup ref `refs/backup/deploy-bevy-on-research-81aecdf` and git bundle | DONE (local only) | `E/deploy-bevy-on-research-81aecdf.bundle` |
| NixosConf 66bc71d | n/a | terminal | zed.nix rust-analyzer comment (branch `fix/zed-rust-analyzer-comment`) | `./scripts/validate affected --base 1722f5c` PASS; committed locally, not merged | `E/receipts/nixosconf/66bc71d/affected.json` |
| 91e1a7a | 167 booted | terminal | `./scripts/test-hooks` | PASS: 28 scenarios, 146 checks, 0 failures | `E/logs/test-hooks-91e1a7a.log` |
| 91e1a7a | 167 booted | terminal | `BEVY_CI_DYNAMIC_BUILD=1 ./scripts/validate full 91e1a7a` | PASS, `build-dynamic PASS`, `verdict=PASS` | `E/receipts/game-dynamic-full-91e1a7a/` |
| 91e1a7a | 167 booted | headless, X11 | `BEVY_GAME_SMOKE=move` (travel vs simulation time, tagged Space cue) | PASS (audibility not verified) | `E/logs/smoke-91e1a7a-move.log` |
| 91e1a7a | 167 booted | headless, X11 | `BEVY_GAME_SMOKE=toggles` | PASS | `E/logs/smoke-91e1a7a-toggles.log` |
| 91e1a7a | 167 booted | headless, X11 | `BEVY_GAME_SMOKE=inspector` (layout-specific coordinates) | PASS | `E/logs/smoke-91e1a7a-inspector.log` |
| 91e1a7a | 167 booted | headless, X11 | `bevy-game` toggles smoke, no MangoHud / `MANGOHUD=1` / `mangohud` wrapper, 5 runs each | PASS 5/5 each | `E/logs/mangohud-triage-2026-12-22/mh3m-x11-*` |
| 91e1a7a | 167 booted | headless, Wayland | same, no MangoHud | PASS 5/5 | `.../mh3m-wayland-none-*` |
| 91e1a7a | 167 booted | headless, Wayland | same, `mangohud` wrapper | FAIL 0/5 (exit 139 at shutdown) | `.../mh3m-wayland-wrapper-*`, `mh3-wayland-backtrace.txt` |
| 91e1a7a | 167 booted | headless, Wayland | same, `MANGOHUD=1` layer | FAIL 0/5 (exit 139 at shutdown). The earlier layer-route PASS holds for X11 only | `.../mh3m-wayland-layer-*` |
| n/a | 167 booted | headless, Wayland | `vkcube --wsi wayland`: none / layer / wrapper | PASS / FAIL (139) / FAIL (139) | `.../mh3-vkcube-wl-*`, `mh3-vkcube-backtrace.txt` |
| n/a | 167 booted | headless, X11 | `vkcube`: none / layer / wrapper | PASS / PASS / PASS | `.../mh3-vkcube-*` |
| n/a | n/a | headless, Wayland | 26.11 closure's `vkcube` with its MangoHud 0.8.4 wrapper | FAIL (139); without MangoHud PASS | `.../mh3-vkcube-2611-*` |

MangoHud triage: the backtrace is `wl_proxy_destroy` from `wayland_data_unref` from
`overlay_DestroySurfaceKHR` inside `libMangoHud.so`, on surface destruction. It reproduces without the
game, so it is a MangoHud Wayland teardown bug (0.8.3 and 0.8.4). No configuration was changed and
nothing was filed upstream.

## Graphics pin for NixOS 26.11 (2026-12-22)

Game branch `fix/graphics-pin-26.11`, commit `d2870f2`. Booted generation 167, running system 169 (switched live).
Host driver is Mesa 26.2.6; "26.11 ICD" is mesa-26.3.2 from the NixosConf candidate through a per-command
`VK_DRIVER_FILES`. Smoke results are read from the `SMOKE PASS` line: `main()` discards `AppExit`, so a
failing smoke exits 0. Rows before the commit ran on a tree with identical `flake.nix` and `flake.lock`.
Logs are under `E/logs/rev6/`.

| Commit | Generation | Session | Command | Status | Log |
|---|---|---|---|---|---|
| 8e2ad3e | 169 | terminal | devShell `vulkaninfo --summary`, 26.11 ICD | FAIL as expected (libLLVM needs GLIBC_2.44) | `p1.1-vulkaninfo-2611.log` |
| 8e2ad3e | 169 | headless, X11 and Wayland | toggles smoke, 26.11 ICD, old pin | PASS (Mesa 26.3.2): the game itself already worked | `p1.1-smoke-toggles-2611-*.log` |
| d2870f2 tree | 169 | terminal | devShell `vulkaninfo --summary`, host and 26.11 ICD | PASS (RADV, 26.2.6 and 26.3.2) | `p1.3-vulkaninfo-*.log` |
| d2870f2 tree | 169 | headless 1280x800, X11 | `move`, `toggles`, `inspector` smokes, both drivers | PASS 6/6 | `p1.3-smoke-*.log` |
| d2870f2 tree | 169 | headless 1920x1080, X11 | `inspector` smoke, both drivers | FAIL (fixed click coordinates assume 1280x800) | `1920x1080-inspector-fail/` |
| d2870f2 tree | 169 | headless, X11 | `scripts/vk-validate cargo dev-static`, both drivers, layer 1.4.363 inserted | PASS, 0 validation messages (synchronisation validation not enabled) | `p1.3-vkvalidate-*.log` |
| d2870f2 tree | 169 | headless, X11 | `scripts/capture` (RenderDoc 1.47), frame triggered through TargetControl | PASS, capture written on both drivers | `p1.3-capture-*.log`, `captures-*/` |
| d2870f2 tree | 169 | headless, X11 | replay through the `renderdoc` Python API | PASS: 329 actions, `degraded=false`, 0 messages (no validation layer active) | `p1.3-replay-*.json` |
| d2870f2 tree | n/a | headless | PrtScrn key triggers a capture | NOT RUN (manual): injected keys never reached RenderDoc, also with the old 1.44 pin | `p1.3-capture-control-144.log` |
| d2870f2 | 169 | terminal | `scripts/test-hooks` | PASS: 28 scenarios, 146 checks, 0 failures | `p1.5-test-hooks-d2870f2.log` |
| d2870f2 | 169 | terminal | `BEVY_CI_DYNAMIC_BUILD=1 ./scripts/validate full d2870f2` | PASS, `build-dynamic PASS`, `verdict=PASS` | `E/receipts/game-dynamic-full-d2870f2/` |
| d2870f2 | 169 | terminal | `scripts/validate cache-protect d2870f2`, then `cache-prune` dry run | PASS; dry run would delete 39 GB (old key), not applied | `p1.5-cache-*.log` |

## Manual-only (not performed by the agent)

- Audible PipeWire blip (an in-app trigger is asserted; audibility is not).
- Real-seat WASD / xkb keyboard input.
- Zed trust-dialog GUI flow, format-on-save, inlay hints, GDB/CodeLLDB debug sessions from the Zed GUI.
- Checking the browser tab that received `wtype` keystrokes during the early test incident (focus was
  on a browser window; `w` and four spaces were sent). All later GUI input was confined to the isolated session.
- Audacity window / load check.

## Resume note (reboot gate)

Historical, as of 2026-12-22: generation 169 was the boot default and had not been booted (the running boot was
167). Superseded by the sections below. `E/RESUME.md` holds the current state.

## NixOS 26.11 acceptance and owner checks (2026-12-24 and 2026-12-25)

Generation 170, NixosConf `8ae045f`, live Hyprland 0.57.2 session. `E/` as above; logs are under `E/logs/rev7/`.

| Check | Status | Log |
|---|---|---|
| Two reboot / root-reset cycles: services, limits, LACT, Vulkan (host, shell, 32-bit), persisted caches | PASS both | `p5.3-cycle1.log`, `p5.3-cycle2.log` |
| GPU regression: Eff0, GameMode, 785 s load (junction 80 °C, memory 74 °C), session input | PASS | `p4.3-gpu.log` |
| Zed 1.32.0 rust-analyzer before the `direnv exec` change | FAIL: downloaded binary, `rustfmt` not found | `p5-zed-rust-analyzer.log` |
| rust-analyzer and rustfmt through `direnv exec .`, format-on-save, inlay hints | PASS (owner observed) | same |
| Zed GDB before the `BEVY_ASSET_ROOT` change | FAIL: no asset loaded; the adapter's `env` key removed the display | `p5-owner.log` |
| Zed GDB through `/usr/bin/env`: breakpoint and assets | PASS (owner observed) | same |
| `cargo dev` on Wayland: WASD and audible blip; `blip.ogg` in Audacity; Zen tab from the 21 Dec incident | PASS (owner observed) | same |
| `scripts/capture` with manual PrtScrn, replay in qrenderdoc | PASS (owner observed) | same |

This supersedes the "Manual-only" list above, except CodeLLDB from the Zed GUI, which remains not run.

The owner checks above were made before the commits that followed them; no log binds them to an exact game commit.

## Runtime-failure test on `cd9c445` and generation 171 (2026-12-25)

`failure_in_the_running_app_exits_non_zero` is ignored by `validate`, so it was run on its own from a clean clone of
`cd9c445` on an isolated headless sway, Wayland. Logs are under `E/logs/rev7/failure-test-cd9c445/`.

| Check | Status | Log |
|---|---|---|
| Run 1 (X11) and run 2 (Wayland), with a helper script pointing at a pre-26.11 sway | FAIL: the game panicked choosing a present mode, before the check | `test-run1-x11-no-dri3.log`, `test-run2-wayland.log` |
| Run 3, current sway, Wayland: exit code 1 and `SMOKE FAIL` | PASS (1 passed) | `test-run3-wayland.log` |
| Generation 171 (NixosConf `8499ba5`): one boot, 0 failed units, scrub guard attached | PASS | `scrub-fix-boot/post-reboot.log` |
