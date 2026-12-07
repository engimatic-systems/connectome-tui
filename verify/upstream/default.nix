{ buildNpmPackage, callPackage, importNpmLock, lib, makeWrapper, nodejs_22, stdenv }:

let
  bun = callPackage ./bun.nix {};
in
buildNpmPackage {
  pname = "connectome-stock-tui";
  version = (lib.importJSON ./package.json).dependencies."@animalabs/connectome-host";
  src = ./.;
  nodejs = nodejs_22;
  npmDeps = importNpmLock { npmRoot = ./.; };
  npmConfigHook = importNpmLock.npmConfigHook;
  dontNpmBuild = true;
  nativeBuildInputs = [ makeWrapper ];

  installPhase = ''
    mkdir -p "$out/lib" "$out/bin"
    cp -R node_modules "$out/lib/"
    makeWrapper ${bun}/bin/bun "$out/bin/connectome-host" \
      --add-flags "$out/lib/node_modules/@animalabs/connectome-host/src/index.ts" \
      --prefix PATH : "${lib.makeBinPath [ bun nodejs_22 ]}" \
      --prefix LD_LIBRARY_PATH : "${lib.makeLibraryPath [ stdenv.cc.cc.lib ]}"
  '';
}
