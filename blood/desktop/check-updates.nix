{
  runCommand,
  jq,
  app,
}:
runCommand "gotham-nix-updates" { nativeBuildInputs = [ jq ]; } ''
  export HOME="$TMPDIR/home" GOTHAM_DATA="$TMPDIR/data"
  bundle="${app}/Applications/Gotham Blood.app"
  apps="$HOME/Applications/Nix App Store Apps/Applications"
  flake="$HOME/.config/nix-app-store"
  mkdir -p "$apps" "$flake"
  worker="$bundle/Contents/MacOS/gotham"

  check() {
    echo '{"api":"updates","input":{"op":"check"}}' | "$worker" desktop-stdio
  }

  check | jq -e '.data.channel == "nix" and .data.managed == false'
  echo '{"root":"root","nodes":{"root":{"inputs":{"gotham":"source"}},"source":{"locked":{"type":"github","owner":"osbyrne","repo":"gotham"}}}}' > "$flake/flake.lock"
  check | jq -e '.data.input == "gotham" and .data.managed == false'
  ln -s "$bundle" "$apps/Gotham Blood.app"
  check | jq -e '.data.channel == "nix" and .data.managed == true and .data.current == "${app.version}"'
  echo '{"api":"updates","input":{"op":"install","version":"9.9.9"}}' |
    "$worker" desktop-stdio | jq -e '.error | contains("Use Nix")'
  touch "$out"
''
