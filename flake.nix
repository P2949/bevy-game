{
  description = "Bevy 3D game: independently locked toolchain, native dependencies and local validation";

  inputs = {
    # General development packages (independent of the workstation's lock).
    nixpkgs.url = "github:NixOS/nixpkgs/c59305bab2065cfecc4944690d9eedbb56f3a9fa";
    # Graphics tooling set: deliberately a separate input. It matches the stable package set
    # that supplies the *host* Vulkan loader/tools (1.4.363 on the workstation's 26.11 line),
    # so the shell's loader, validation layers and RenderDoc do not skew from the host.
    # This is a loader/tooling compatibility boundary, NOT a driver pin: the host's RADV ICD
    # is always used. The set's glibc must be at least as new as the host driver's, or the
    # tools cannot load it; a 26.05 (glibc 2.42) set cannot load the 26.11 driver.
    nixpkgs-graphics.url = "github:NixOS/nixpkgs/278fc0985ac9e8660f513971a9192699f0b63dd1";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs =
    {
      nixpkgs,
      nixpkgs-graphics,
      rust-overlay,
      ...
    }:
    let
      system = "x86_64-linux";
      pkgs = import nixpkgs {
        inherit system;
        overlays = [ (import rust-overlay) ];
      };
      gfx = import nixpkgs-graphics { inherit system; };
      inherit (pkgs) lib;

      # Latest stable Rust, fixed by flake.lock (rust-overlay). Never nightly.
      rust = pkgs.rust-bin.stable.latest.default.override {
        extensions = [
          "rust-src"
          "rust-analyzer"
          "rustfmt"
          "clippy"
        ];
      };

      # Libraries Bevy/winit/wgpu/cpal load at link time or via dlopen.
      runtimeLibs = [
        pkgs.wayland
        pkgs.libxkbcommon
        pkgs.libx11
        pkgs.libxcursor
        pkgs.libxi
        pkgs.libxrandr
        pkgs.libxcb
        pkgs.alsa-lib
        pkgs.udev
        gfx.vulkan-loader
      ];
      libPath = lib.makeLibraryPath runtimeLibs;

      # Cargo reads CARGO_TARGET_<triple>_RUSTFLAGS in preference to .cargo/config.toml
      # rustflags, so the shell supplies the complete set: LLD plus an RPATH to the Nix
      # runtime libraries (scoped to binaries built here; no LD_LIBRARY_PATH anywhere).
      rustflags = lib.concatStringsSep " " [
        "-C link-arg=-fuse-ld=lld"
        "-C link-arg=-Wl,-rpath,${libPath}"
      ];
    in
    {
      devShells.${system}.default = pkgs.mkShell {
        packages = [
          rust
          pkgs.clang
          pkgs.lld
          pkgs.pkg-config
          pkgs.cmake
          pkgs.ninja
          pkgs.git
          pkgs.git-lfs
          pkgs.gdb
          # Nix-built CodeLLDB DAP adapter (never a downloaded binary); see docs/validation-evidence.md.
          pkgs.vscode-extensions.vadimcn.vscode-lldb.adapter
          pkgs.cargo-nextest
          pkgs.cargo-deny
          pkgs.cargo-expand
          pkgs.ffmpeg-full
          pkgs.perf
          pkgs.jq
          pkgs.coreutils
          pkgs.util-linux
          # Graphics tools from the host-matching set.
          gfx.vulkan-tools
          gfx.vulkan-validation-layers
          gfx.renderdoc
        ]
        ++ runtimeLibs;

        RUST_SRC_PATH = "${rust}/lib/rustlib/src/rust/library";
        CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER = "${pkgs.clang}/bin/clang";
        CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS = rustflags;
        # Runtime library directories, for diagnostics wrappers that must hand them to ONE process
        # (RenderDoc's dlopen hook ignores the executable's RUNPATH). Never exported as LD_LIBRARY_PATH.
        BEVY_GAME_RUNTIME_LIBS = libPath;
        # Paths used by opt-in diagnostics wrappers (scripts/vk-validate, scripts/capture).
        BEVY_GAME_VALIDATION_LAYER_PATH = "${gfx.vulkan-validation-layers}/share/vulkan/explicit_layer.d";
        BEVY_GAME_RENDERDOC_LAYER_PATH = "${gfx.renderdoc}/share/vulkan/implicit_layer.d";
      };
    };
}
