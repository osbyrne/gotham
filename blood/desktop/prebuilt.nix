{
  stdenvNoCC,
  fetchurl,
  _7zz,
}:
stdenvNoCC.mkDerivation rec {
  pname = "gotham-blood";
  version = "0.1.0";
  src = fetchurl {
    url = "https://github.com/osbyrne/gotham/releases/download/v${version}/Gotham-Blood-${version}-macos-arm64.dmg";
    sha256 = "0bf9b4b3f67dc3b7cac0c42e2fe901494b7e3a7190c8878989e6361ffd8ffb36";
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
