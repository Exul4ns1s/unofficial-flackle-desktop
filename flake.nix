{
  description = "Flackle for Linux (unofficial Tauri client)";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs = { self, nixpkgs }:
    let
      system = "x86_64-linux";
      pkgs = nixpkgs.legacyPackages.${system};

      runtimeLibs = with pkgs; [
        webkitgtk_4_1
        gtk3
        libsoup_3
        glib
        glib-networking
        openssl
        librsvg
        libayatana-appindicator
        xdotool
        dbus
      ];
      gst = with pkgs.gst_all_1; [
        gstreamer
        gst-plugins-base
        gst-plugins-good
        gst-plugins-bad
        gst-libav
      ];
    in
    {
      packages.${system}.default = pkgs.rustPlatform.buildRustPackage {
        pname = "flackle-linux";
        version = "0.1.0";
        src = self;
        cargoLock.lockFile = ./Cargo.lock;
        nativeBuildInputs = with pkgs; [ pkg-config wrapGAppsHook3 ];
        buildInputs = runtimeLibs ++ gst;
        doCheck = false;
        preFixup = ''
          gappsWrapperArgs+=(
            --prefix LD_LIBRARY_PATH : ${pkgs.lib.makeLibraryPath [ pkgs.libayatana-appindicator ]}
          )
        '';
        postInstall = ''
          install -Dm644 icons/badges/icon-0.png $out/share/icons/hicolor/64x64/apps/flackle.png
          install -Dm644 flackle.desktop $out/share/applications/flackle.desktop
        '';
      };

      devShells.${system} = {
      default = pkgs.mkShell {
        nativeBuildInputs = with pkgs; [ pkg-config cargo rustc rustfmt clippy ];
        buildInputs = runtimeLibs ++ gst;
        LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath [ pkgs.libayatana-appindicator ];
        GIO_MODULE_DIR = "${pkgs.glib-networking}/lib/gio/modules/";
        GST_PLUGIN_SYSTEM_PATH_1_0 = pkgs.lib.makeSearchPathOutput "lib" "lib/gstreamer-1.0" gst;
      };

      # Chromium (CEF) build. cef-dll-sys downloads the prebuilt CEF distribution at build
      # time; these are the system libraries libcef.so links against.
      cef =
        let
          cefLibs = with pkgs; [
            glib gtk4 gtk3 pango cairo gdk-pixbuf atk at-spi2-atk at-spi2-core
            nss nspr cups dbus expat alsa-lib libdrm mesa libgbm libGL vulkan-loader
            libxkbcommon wayland pipewire libpulseaudio systemd fontconfig freetype
            libx11 libxcomposite libxdamage libxext libxfixes
            libxrandr libxcb libxshmfence libva openssl
          ];
        in
        pkgs.mkShell {
          nativeBuildInputs = with pkgs; [ pkg-config cargo rustc rustfmt clippy cmake ninja python3 ];
          buildInputs = cefLibs;
          # /run/opengl-driver/lib holds NixOS's GPU drivers (NVIDIA, Mesa). Without it Chromium
          # falls back to software rendering, which makes the app very slow.
          LD_LIBRARY_PATH = "/run/opengl-driver/lib:" + pkgs.lib.makeLibraryPath cefLibs;
        };
      };
    };
}
