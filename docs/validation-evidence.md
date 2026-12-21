# Validation evidence

Recorded on the implementing workstation (RADV GFX1201, Mesa 26.2.6, Vulkan loader 1.4.341.0).
Statuses: PASS / FAIL / BLOCKED / NOT RUN.

## Provenance

- Bevy `main` at `addd6a4822e8ef2cb462c224a9007d3fd555cf95` (0.20.0-dev, edition 2024, MSRV 1.100.0), pinned by `rev` and `Cargo.lock`.
- Rust 1.100.1 stable via rust-overlay. Graphics tools/layers from the stable nixpkgs that matches the host loader.
- Host and shell `vulkaninfo --summary` agree: instance 1.4.341, RADV RX 9070 XT (Mesa 26.2.6) plus llvmpipe,
  same ICD directory `/run/opengl-driver`. The shell additionally lists `VK_LAYER_RENDERDOC_Capture`.
  The validation layer is *available* but never enabled except through `scripts/vk-validate`.

## Results

| Area | Status | Evidence |
|---|---|---|
| fmt, clippy `-D warnings` (default, dev), nextest (8 tests), doctests, cargo-deny | PASS | local gate and CI-owned worktree gate |
| Feature graph (wayland+x11, dylib only with `fast-link`) | PASS | `scripts/validate` stage `feature-graph` |
| Native Wayland run on RADV, textured scene, gizmos, FPS overlay | PASS | live Hyprland session, screenshot |
| Scripted input smoke (move, Space audio trigger) | PASS | headless sway, synthetic input, `SMOKE RESULT` |
| Inspector edit of `Player.speed` | PASS | `SMOKE INSPECTOR EDIT RESULT` |
| Asset hot reload (same PID) | PASS | log `Reloaded textures/ground.png` |
| Dynamic-link `cargo dev` | PASS | 4 `libbevy_dylib.so` mappings |
| RenderDoc capture + replay over XWayland | PASS (headless sway) | 369 actions, 37 draws, no problems |
| RenderDoc on live Hyprland XWayland | NOT RUN | |
| GDB on headless test binary | PASS | breakpoint, bt, args, finish |
| GDB on windowed game / from Zed; CodeLLDB from Zed | NOT RUN / BLOCKED | no Zed DAP discovery of the Nix adapter |
| Pre-push hook acceptance suite (60 checks) | PASS | `scripts/test-hooks`, disposable fixtures |
| Cold qualification, empty CI cache | PASS | 20:37 wall, 8.7 GB RSS, 709 units compiled |
| Warm qualification (2nd/3rd/4th commit) | PASS | 55-83 s wall, `Compiling=2`, single env-keyed target |
| Audible audio | NOT RUN | PipeWire stream node seen, sound not heard |
| OS-level keyboard on the real seat | NOT RUN | injection into the live session was stopped for safety |
| Zed GUI behaviour, MangoHud, perf, Blender/Audacity/FFmpeg round trips | NOT RUN | |

## Incident

During early testing, `wtype` keystrokes were sent while the user's browser was focused, and test game windows
briefly opened on the user's workspace. Injection into the live session was stopped; all later GUI tests used an
isolated headless sway session with focus checks.
