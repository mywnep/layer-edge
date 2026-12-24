{
  description = "Wayland input method edge indicator";

  inputs.nixpkgs.url = "https://channels.nixos.org/nixos-unstable/nixexprs.tar.xz";

  outputs = { self, nixpkgs }:
    let
      inherit (nixpkgs) lib;
      eachSystem = lib.genAttrs [ "x86_64-linux" "aarch64-linux" ];
      manifest = (builtins.fromTOML (builtins.readFile ./Cargo.toml)).package;
    in {
      packages = eachSystem (system:
        let
          pkgs = nixpkgs.legacyPackages.${system};
        in rec {
          default = layer-edge;
          layer-edge = pkgs.rustPlatform.buildRustPackage {
            pname = manifest.name;
            inherit (manifest) version;
            src = lib.fileset.toSource {
              root = ./.;
              fileset = lib.fileset.unions [ ./Cargo.toml ./Cargo.lock ./src ./tests ];
            };
            cargoLock.lockFile = ./Cargo.lock;

            nativeBuildInputs = [ pkgs.pkg-config pkgs.makeWrapper ];
            buildInputs = [ pkgs.dbus ];
            nativeCheckInputs = [ pkgs.dbus ];

            postInstall = ''
              desktop="$out/share/applications/layer-edge-settings.desktop"
              install -Dm644 ${./packaging/arch/layer-edge-settings.desktop} "$desktop"
              substituteInPlace "$desktop" \
                --replace-fail 'Exec=layer-edge ' "Exec=$out/bin/layer-edge "
            '';

            # CPUI resolves these shared libraries at runtime.
            postFixup = ''
              wrapProgram "$out/bin/layer-edge" \
                --prefix LD_LIBRARY_PATH : ${lib.makeLibraryPath [
                  pkgs.wayland pkgs.libxkbcommon pkgs.fontconfig
                ]}
            '';

            meta = {
              inherit (manifest) description;
              license = lib.licenses.gpl3Only;
              mainProgram = "layer-edge";
              platforms = lib.platforms.linux;
            };
          };
        });
    };
}
