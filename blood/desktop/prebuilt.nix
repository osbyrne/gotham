{
  stdenvNoCC,
  fetchurl,
  _7zz,
}:
stdenvNoCC.mkDerivation rec {
  pname = "gotham-blood";
  version = "0.2.0";
  src = fetchurl {
    url = "https://github.com/osbyrne/gotham/releases/download/v${version}/Gotham-Blood-${version}-macos-arm64.dmg";
    sha256 = "c1c56b4dcede867e77d7884d78e44511e4a949ed2a2e0618556766a9c66f6dfb";
  };

  unpackPhase = ''
    ${_7zz}/bin/7zz x -sns- "$src" "Gotham Blood.app"
  '';
  dontFixup = true;
  installPhase = ''
    mkdir -p "$out/Applications" "$out/bin"
    test -x "Gotham Blood.app/Contents/MacOS/gotham-blood"
    test -x "Gotham Blood.app/Contents/MacOS/gotham"
    cp -R "Gotham Blood.app" "$out/Applications/"
    ln -s "../Applications/Gotham Blood.app/Contents/MacOS/gotham-blood" "$out/bin/gotham-blood"
  '';
  meta = {
    mainProgram = "gotham-blood";
    platforms = [ "aarch64-darwin" ];
  };
}
