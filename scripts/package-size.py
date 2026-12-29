"""Read logical bundle size and transfer size from the same signed Mac archive."""
from pathlib import Path, PurePosixPath
import plistlib
import sys
from zipfile import ZipFile


def measure(archive, version):
    with ZipFile(archive) as package:
        info = plistlib.loads(package.read("Phaseglass.app/Contents/Info.plist"))
        if info["CFBundleShortVersionString"] != version:
            raise ValueError(f"{archive} is not version {version}. Run scripts/package-mac.sh")
        bundle = sum(entry.file_size for entry in package.infolist()
                     if entry.filename.startswith("Phaseglass.app/")
                     and not PurePosixPath(entry.filename).name.startswith("._"))
    return bundle, archive.stat().st_size


if __name__ == "__main__":
    app, download = measure(Path(sys.argv[1]), sys.argv[2])
    print(f"{download / 1e6:.1f} MB download · {app / 1e6:.1f} MB app")
