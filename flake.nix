{
  description = "Flackle for Linux (unofficial Tauri client)";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs = { self, nixpkgs }:
    let
      system = "x86_64-linux";
      pkgs = nixpkgs.legacyPackages.${system};

      gst = with pkgs.gst_all_1; [
        gstreamer
        gst-plugins-base
        gst-plugins-good
        gst-plugins-bad # webrtcbin, dtls, srtp
        gst-libav
        pkgs.libnice # "nice" ICE element used by webrtcbin
      ];

      # Experimental: WebKitGTK with WebRTC (GStreamer backend) for voice/video calls.
      # nixpkgs builds it with the GTK default ENABLE_WEB_RTC=OFF, which compiles WebRTC out.
      # Building this takes hours: it's WebKit compiled from source.
      webkitgtk-webrtc = pkgs.webkitgtk_4_1.overrideAttrs (old: {
        pname = "webkitgtk-webrtc";
        # ENABLE_WEB_RTC is a "private" option defaulting to OFF on GTK, independent of
        # ENABLE_EXPERIMENTAL_FEATURES (turning that on drags in Vulkan, WebXR/OpenXR, ...).
        cmakeFlags = old.cmakeFlags ++ [
          "-DENABLE_WEB_RTC=ON"
          "-DUSE_GSTREAMER_WEBRTC=ON"
          "-DUSE_LIBRICE=OFF" # librice isn't in nixpkgs; use libnice for ICE instead
        ];
        buildInputs = old.buildInputs ++ gst ++ [ pkgs.openssl ];
        doCheck = false;
      });

      runtimeLibsWith = webkit: with pkgs; [
        webkit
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

      mkPackage = webkit: pkgs.rustPlatform.buildRustPackage {
        pname = "flackle-linux";
        version = "0.1.0";
        src = self;
        cargoLock.lockFile = ./Cargo.lock;
        nativeBuildInputs = with pkgs; [ pkg-config wrapGAppsHook3 ];
        buildInputs = runtimeLibsWith webkit ++ gst;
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

      mkShell = webkit: pkgs.mkShell {
        nativeBuildInputs = with pkgs; [ pkg-config cargo rustc rustfmt clippy ];
        buildInputs = runtimeLibsWith webkit ++ gst;
        LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath [ pkgs.libayatana-appindicator ];
        GIO_MODULE_DIR = "${pkgs.glib-networking}/lib/gio/modules/";
        GST_PLUGIN_SYSTEM_PATH_1_0 = pkgs.lib.makeSearchPathOutput "lib" "lib/gstreamer-1.0" gst;
      };
    in
    {
      packages.${system} = {
        default = mkPackage pkgs.webkitgtk_4_1;
        webrtc = mkPackage webkitgtk-webrtc;
        inherit webkitgtk-webrtc;
      };

      devShells.${system} = {
        default = mkShell pkgs.webkitgtk_4_1;
        webrtc = mkShell webkitgtk-webrtc;
      };
    };
}
