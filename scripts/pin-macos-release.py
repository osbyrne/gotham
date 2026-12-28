"""Pin the published Apple Silicon Gotham Blood image after verifying its build checksum."""

import hashlib
import re
import sys
from pathlib import Path

tag, published_image, built_image = sys.argv[1:]
if not re.fullmatch(r"v\d+\.\d+\.\d+", tag):
    sys.exit("Expected a stable vX.Y.Z release")
version = tag[1:]
pin = Path("blood/desktop/prebuilt.nix")
source = pin.read_text()
(previous,) = re.findall(r'  version = "(\d+\.\d+\.\d+)";', source)
if tuple(map(int, previous.split("."))) > tuple(map(int, version.split("."))):
    sys.exit("Refusing to downgrade the prebuilt release")

with Path(published_image).open("rb") as stream:
    digest = hashlib.file_digest(stream, "sha256").hexdigest()
with Path(built_image).open("rb") as stream:
    expected = hashlib.file_digest(stream, "sha256").hexdigest()
if digest != expected:
    sys.exit(f"Checksum mismatch for {published_image}")

updated = source.replace(f'version = "{previous}"', f'version = "{version}"', 1)
updated, count = re.subn(
    r'(sha256 = ")[0-9a-f]{64}(")',
    lambda m: f"{m[1]}{digest}{m[2]}",
    updated,
)
if count != 1:
    sys.exit("Unexpected prebuilt.nix hash layout")
pin.write_text(updated)
