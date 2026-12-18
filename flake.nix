{
  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-26.11";

  outputs =
    { nixpkgs, ... }:
    let
      systems = [
        "x86_64-linux"
        "aarch64-linux"
        "aarch64-darwin"
      ];
      forAllSystems = f: nixpkgs.lib.genAttrs systems (system: f nixpkgs.legacyPackages.${system});
    in
    {
      packages = forAllSystems (pkgs: {
        default = pkgs.rustPlatform.buildRustPackage {
          pname = "mulan";
          version = (pkgs.lib.importTOML ./Cargo.toml).workspace.package.version;
          src = ./.;
          cargoLock = {
            lockFile = ./Cargo.lock;
            # Fetch git dependencies (`mitsein`) without requiring hashes.
            allowBuiltinFetchGit = true;
          };
          cargoBuildFlags = [ "--package=mulan" ];
          doCheck = false; # CI runs the tests anyway.
        };
      });
    };
}
