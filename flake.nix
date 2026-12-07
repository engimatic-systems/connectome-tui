{
  description = "Detachable terminal client for a Connectome resident";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-26.05";

  outputs = { self, nixpkgs }:
    let
      system = "x86_64-linux";
      pkgs = nixpkgs.legacyPackages.${system};
      inherit (pkgs) lib;
      client = pkgs.rustPlatform.buildRustPackage {
        pname = "connectome-tui";
        version = (builtins.fromTOML (builtins.readFile ./Cargo.toml)).package.version;
        src = lib.fileset.toSource {
          root = ./.;
          fileset = lib.fileset.unions [ ./Cargo.toml ./Cargo.lock ./src ];
        };
        cargoLock.lockFile = ./Cargo.lock;
        doInstallCheck = true;
        installCheckPhase = ''
          "$out/bin/connectome-tui" --help
        '';
        meta.mainProgram = "connectome-tui";
      };
      suite = lib.fileset.toSource {
        root = ./verify;
        fileset = lib.fileset.fileFilter (f: f.hasExt "py" || f.hasExt "ts") ./verify;
      };
      stock = pkgs.callPackage ./verify/upstream {};
      python = pkgs.python3.withPackages (p: [ p.pyte p.websocket-client ]);
    in {
      packages.${system} = { default = client; connectome-tui = client; };
      checks.${system}.parity = pkgs.runCommand "connectome-tui-parity" {
        nativeBuildInputs = [ python ];
      } ''
        export HOME="$TMPDIR" TZ=UTC PYTHONDONTWRITEBYTECODE=1
        export LANG=C.UTF-8
        host=${stock}/bin/connectome-host
        client=${client}/bin/connectome-tui
        mkdir -p "$out"
        python ${suite}/parity.py "$host" "$client" "$TMPDIR/chat.json.gz"
        python ${suite}/quit.py "$host" "$client" "$TMPDIR/quit.json.gz"
        python ${suite}/compare.py "$TMPDIR/chat.json.gz" "$TMPDIR/quit.json.gz"
        python ${suite}/detach.py "$host" "$client"
        touch "$out/passed"
      '';
    };
}
