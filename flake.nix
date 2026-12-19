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

      devShells.${system}.default = pkgs.mkShell {
        nativeBuildInputs = with pkgs; [ pkg-config cargo rustc rustfmt clippy ];
        buildInputs = runtimeLibs ++ gst;
        LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath [ pkgs.libayatana-appindicator ];
        GIO_MODULE_DIR = "${pkgs.glib-networking}/lib/gio/modules/";
        GST_PLUGIN_SYSTEM_PATH_1_0 = pkgs.lib.makeSearchPathOutput "lib" "lib/gstreamer-1.0" gst;
      };
    };
}
