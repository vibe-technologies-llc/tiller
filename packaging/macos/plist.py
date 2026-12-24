import plistlib
import sys
from pathlib import Path

BUNDLE_IDENTIFIER = "app.tiller.desktop"
MINIMUM_MACOS = "12.0"
LOCAL_NETWORK_REASON = (
    "tiller connects to Klipper printers on your local network and looks for them when you add one."
)


def main(argv: list[str]) -> int:
    if len(argv) != 3:
        sys.stderr.write("usage: plist.py <version> <output>\n")
        return 2

    version = argv[1]
    output = Path(argv[2])
    info = {
        "CFBundleDevelopmentRegion": "en",
        "CFBundleDisplayName": "tiller",
        "CFBundleExecutable": "tiller",
        "CFBundleIconFile": "tiller",
        "CFBundleIdentifier": BUNDLE_IDENTIFIER,
        "CFBundleInfoDictionaryVersion": "6.0",
        "CFBundleName": "tiller",
        "CFBundlePackageType": "APPL",
        "CFBundleShortVersionString": version,
        "CFBundleVersion": version,
        "LSApplicationCategoryType": "public.app-category.utilities",
        "LSMinimumSystemVersion": MINIMUM_MACOS,
        "NSHighResolutionCapable": True,
        "NSLocalNetworkUsageDescription": LOCAL_NETWORK_REASON,
        "NSSupportsAutomaticGraphicsSwitching": True,
    }

    output.parent.mkdir(parents=True, exist_ok=True)
    with output.open("wb") as handle:
        plistlib.dump(info, handle, sort_keys=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))
