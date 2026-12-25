{
  lib,
  stdenv,
  rustPlatform,
  fetchurl,
  fetchzip,
  darwin,
  rcodesign,
  sqlite,
  runCommand,
}:
let
  version = (lib.importTOML ../../Cargo.toml).package.version;
  worker = rustPlatform.buildRustPackage {
    pname = "gotham-worker";
    inherit version;
    src = lib.fileset.toSource {
      root = ../..;
      fileset = lib.fileset.unions [
        ../../Cargo.toml
        ../../Cargo.lock
        ../../src
        ../../tests
      ];
    };
    buildInputs = [ sqlite ];
    cargoLock = {
      lockFile = ../../Cargo.lock;
      outputHashes."mac-app-updater-0.1.0" = "sha256-ADl84rcsivcTShzWkYlx2PFMvBtx94gOT4TbpGVzAoI=";
    };
    cargoBuildFlags = [
      "--bin"
      "gotham"
    ];
    cargoTestFlags = [
      "--test"
      "desktop"
    ];
  };
  compiler = fetchurl {
    url = "https://github.com/anomalyco/blood/releases/download/v0.0.22/blood-0.0.22-macos-arm64.tar.gz";
    hash = "sha256-wlmQ7/F4ffChvgSmYXP19Gwy0MnJB2bsOyinDW8X1cQ=";
  };
  # Use Blood workspace members for native UI sources. Blood's external
  # package compiler does not recognize Nix store paths as system headers.
  commits = lib.unique (
    map builtins.head (
      builtins.filter builtins.isList (
        builtins.split ''commit: "([a-f0-9]{40})"'' (builtins.readFile ./package.lock)
      )
    )
  );
  packages =
    assert builtins.length commits == 1;
    fetchzip {
      url = "https://codeload.github.com/anomalyco/blood/tar.gz/${lib.head commits}";
      extension = "tar.gz";
      hash = "sha256-cKTClYp7lGg7g7yUDybvZFtJP488VRgGp9hx7z3NXhI=";
    };
  window = stdenv.mkDerivation {
    pname = "gotham-window";
    inherit version;
    src = lib.cleanSourceWith {
      src = ./.;
      filter =
        path: type:
        type == "regular"
        && (lib.hasSuffix ".blood" path || lib.hasSuffix ".m" path || baseNameOf path == "package.lock");
    };
    nativeBuildInputs = [ darwin.sigtool ];
    dontFixup = true;
    buildPhase = ''
      mkdir sdk app pkg
      tar xzf ${compiler} -C sdk
      export HOME="$TMPDIR" BLOOD_CC="$(command -v clang)" BLOOD_OFFLINE=1
      mv *.blood *.m app/
      substituteInPlace app/package.blood \
        --replace-fail 'source: .Blood, ' "" \
        --replace-fail ', allow_callbacks: ["blood_ui_live_relayout_cb"]' ""
      cp -R ${packages}/pkg/{ui,verify,abi} pkg/
      awk -F'"' 'BEGIN { printf "Workspace { members: [\"app\", \"pkg/verify\"" }
        /path: "/ { printf ", \"%s\"", $2 }
        END { print "] }" }' package.lock > workspace.blood
      mv package.lock upstream.lock
      sdk/blood build gotham.main -o gotham-blood
    '';
    installPhase = ''
      codesign --force --sign - gotham-blood
      install -Dm755 gotham-blood "$out/bin/gotham-blood"
    '';
  };
in
runCommand "gotham-blood-${version}"
  {
    inherit version;
    pname = "gotham-blood";
    meta = {
      mainProgram = "gotham-blood";
      platforms = [ "aarch64-darwin" ];
    };
  }
  ''
    app="$out/Applications/Gotham Blood.app"
    mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" "$out/bin"
    cp ${./Info.plist} "$app/Contents/Info.plist"
    cp ${../../update-ed25519.pub} "$app/Contents/Resources/update-ed25519.pub"
    cp ${../../assets/icon.icns} "$app/Contents/Resources/icon.icns"
    cp ${../../assets/menu.png} "$app/Contents/Resources/menu.png"
    cp ${worker}/bin/gotham ${window}/bin/gotham-blood "$app/Contents/MacOS/"
    chmod -R u+w "$app"
    ${rcodesign}/bin/rcodesign sign "$app"
    ln -s "$app/Contents/MacOS/gotham-blood" "$out/bin/gotham-blood"
  ''
