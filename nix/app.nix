{
  lib,
  stdenv,
  rustPlatform,
  fetchurl,
  darwin,
  rcodesign,
  sqlite,
  runCommand,
  updater,
}:
let
  version = (lib.importTOML ../Cargo.toml).package.version;
  hashes = import ./output-hashes.nix;
  app = rustPlatform.buildRustPackage {
    pname = "gotham";
    inherit version;
    src = lib.fileset.toSource {
      root = ../.;
      fileset = lib.fileset.unions [
        ../Cargo.toml
        ../Cargo.lock
        ../build.rs
        ../native
        ../src
        ../tests
      ];
    };
    buildInputs = [ sqlite ];
    cargoLock = {
      lockFile = ../Cargo.lock;
      outputHashes = hashes;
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
  # The updater helper is built from the pinned `updater` input with the Blood compiler.
  updaterHelper = stdenv.mkDerivation {
    pname = "app-updater";
    version = "1.0.0";
    src = updater;
    nativeBuildInputs = [ darwin.sigtool ];
    dontConfigure = true;
    dontFixup = true;
    buildPhase = ''
      mkdir sdk
      tar xzf ${compiler} -C sdk
      export HOME="$TMPDIR" BLOOD_CC="$(command -v clang)" BLOOD_OFFLINE=1
      sdk/blood build app_updater_macos.main --release --emit exe -o app-updater
    '';
    installPhase = ''
      codesign --force --sign - app-updater
      install -Dm755 app-updater "$out/bin/app-updater"
    '';
  };
in
runCommand "gotham-${version}"
  {
    inherit version;
    nativeBuildInputs = [ rcodesign ];
    passthru = {
      inherit app version;
      exe = "${app}/bin/gotham";
    };
  }
  ''
    app="$out/Applications/Gotham.app"
    mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" "$out/bin"
    cp ${../assets/Info.plist} "$app/Contents/Info.plist"
    cp ${../update-ed25519.pub} "$app/Contents/Resources/update-ed25519.pub"
    cp ${../assets/icon.icns} "$app/Contents/Resources/icon.icns"
    cp ${../assets/menu.png} "$app/Contents/Resources/menu.png"
    cp ${app}/bin/gotham ${updaterHelper}/bin/app-updater "$app/Contents/MacOS/"
    chmod -R u+w "$app"
    ${rcodesign}/bin/rcodesign sign "$app/Contents/MacOS/app-updater"
    ${rcodesign}/bin/rcodesign sign "$app"
    ln -s "$app/Contents/MacOS/gotham" "$out/bin/gotham"
  ''
