import shutil
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

ICO_SIZES = (16, 24, 32, 48, 64, 128, 256)
ICONSET_FILES = (
    ("icon_16x16.png", 16),
    ("icon_16x16@2x.png", 32),
    ("icon_32x32.png", 32),
    ("icon_32x32@2x.png", 64),
    ("icon_128x128.png", 128),
    ("icon_128x128@2x.png", 256),
    ("icon_256x256.png", 256),
    ("icon_256x256@2x.png", 512),
    ("icon_512x512.png", 512),
    ("icon_512x512@2x.png", 1024),
)
ICNS_CHUNKS = (
    (b"icp4", 16),
    (b"icp5", 32),
    (b"ic11", 32),
    (b"icp6", 64),
    (b"ic12", 64),
    (b"ic07", 128),
    (b"ic08", 256),
    (b"ic13", 256),
    (b"ic09", 512),
    (b"ic14", 512),
    (b"ic10", 1024),
)


def rasterise(svg: Path, size: int, destination: Path) -> None:
    rsvg = shutil.which("rsvg-convert")
    if rsvg:
        subprocess.run(
            [rsvg, "-w", str(size), "-h", str(size), "-o", str(destination), str(svg)],
            check=True,
        )
        return

    magick = shutil.which("magick")
    if magick:
        density = str(max(192, size * 2))
        subprocess.run(
            [
                magick,
                "-background",
                "none",
                "-density",
                density,
                str(svg),
                "-resize",
                f"{size}x{size}",
                "-depth",
                "8",
                f"PNG32:{destination}",
            ],
            check=True,
        )
        return

    raise RuntimeError("neither rsvg-convert nor magick was found on PATH")


def make_ico(svg: Path, output: Path) -> None:
    with tempfile.TemporaryDirectory() as work_name:
        work = Path(work_name)
        images = []
        for size in ICO_SIZES:
            png_path = work / f"{size}.png"
            rasterise(svg, size, png_path)
            images.append((size, png_path.read_bytes()))

    offset = 6 + 16 * len(images)
    header = bytearray(struct.pack("<HHH", 0, 1, len(images)))
    payload = bytearray()

    for size, data in images:
        dimension = 0 if size == 256 else size
        header.extend(
            struct.pack("<BBBBHHII", dimension, dimension, 0, 0, 1, 32, len(data), offset)
        )
        payload.extend(data)
        offset += len(data)

    output.parent.mkdir(parents=True, exist_ok=True)
    output.write_bytes(bytes(header + payload))


def make_icns(svg: Path, output: Path) -> None:
    output.parent.mkdir(parents=True, exist_ok=True)
    iconutil = shutil.which("iconutil")

    with tempfile.TemporaryDirectory() as work_name:
        work = Path(work_name)
        rendered: dict[int, Path] = {}
        needed_sizes = sorted({size for _, size in ICONSET_FILES})

        for size in needed_sizes:
            png_path = work / f"{size}.png"
            rasterise(svg, size, png_path)
            rendered[size] = png_path

        if iconutil:
            iconset = work / "tiller.iconset"
            iconset.mkdir()
            for filename, size in ICONSET_FILES:
                shutil.copyfile(rendered[size], iconset / filename)
            subprocess.run(
                [iconutil, "-c", "icns", "-o", str(output), str(iconset)],
                check=True,
            )
            return

        body = bytearray()
        for tag, size in ICNS_CHUNKS:
            data = rendered[size].read_bytes()
            body.extend(tag)
            body.extend(struct.pack(">I", 8 + len(data)))
            body.extend(data)

        output.write_bytes(b"icns" + struct.pack(">I", 8 + len(body)) + bytes(body))


def main(argv: list[str]) -> int:
    if len(argv) != 4 or argv[1] not in ("ico", "icns"):
        sys.stderr.write("usage: icon.py ico|icns <svg> <output>\n")
        return 2

    kind, svg, output = argv[1], Path(argv[2]), Path(argv[3])
    if kind == "ico":
        make_ico(svg, output)
    else:
        make_icns(svg, output)
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))
