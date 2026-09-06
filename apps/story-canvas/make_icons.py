#!/usr/bin/env python3
"""Build Story Canvas icons from the master mark (or a drawn fallback)."""

from __future__ import annotations

import io
from pathlib import Path

HERE = Path(__file__).resolve().parent
ICONS = HERE / "icons"
MASTER = ICONS / "app-icon-master.png"
SIZES = (16, 32, 48, 64, 128, 256, 512, 1024)
ICNS_TYPES = {
    16: "icp4",
    32: "icp5",
    64: "icp6",
    128: "ic07",
    256: "ic08",
    512: "ic09",
    1024: "ic10",
}


def _draw_fallback(size: int = 1024):
    from PIL import Image, ImageDraw, ImageFont, ImageFilter

    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    draw = ImageDraw.Draw(img)
    pad = int(size * 0.07)
    # charcoal squircle
    draw.rounded_rectangle((pad, pad, size - pad, size - pad), radius=int(size * 0.22), fill=(15, 17, 22, 255))
    # copper tile
    inner = int(size * 0.26)
    tile = (inner, inner, size - inner, size - inner)
    draw.rounded_rectangle(tile, radius=int(size * 0.12), fill=(196, 92, 38, 255))
    highlight = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    hd = ImageDraw.Draw(highlight)
    hd.rounded_rectangle(tile, radius=int(size * 0.12), fill=(240, 160, 90, 90))
    highlight = highlight.filter(ImageFilter.GaussianBlur(radius=size * 0.04))
    img = Image.alpha_composite(img, highlight)
    draw = ImageDraw.Draw(img)
    try:
        font = ImageFont.truetype("DejaVuSerif-Bold.ttf", int(size * 0.28))
    except OSError:
        font = ImageFont.load_default()
    text = "SC"
    bbox = draw.textbbox((0, 0), text, font=font)
    tw, th = bbox[2] - bbox[0], bbox[3] - bbox[1]
    draw.text(((size - tw) / 2 - bbox[0], (size - th) / 2 - bbox[1] - size * 0.02), text, fill=(27, 23, 20, 255), font=font)
    return img


def _draw_header_mark(size: int = 32):
    """Opaque copper tile for the status header. Tk PhotoImage turns alpha into white."""
    from PIL import Image, ImageDraw, ImageFont

    copper = (196, 92, 38)
    ink = (27, 23, 20)
    img = Image.new("RGB", (size, size), copper)
    draw = ImageDraw.Draw(img)
    try:
        font = ImageFont.truetype("DejaVuSerif-Bold.ttf", max(12, int(size * 0.42)))
    except OSError:
        font = ImageFont.load_default()
    text = "SC"
    bbox = draw.textbbox((0, 0), text, font=font)
    tw, th = bbox[2] - bbox[0], bbox[3] - bbox[1]
    draw.text(
        ((size - tw) / 2 - bbox[0], (size - th) / 2 - bbox[1] - size * 0.04),
        text,
        fill=ink,
        font=font,
    )
    return img


def _load_master():
    from PIL import Image

    if MASTER.is_file():
        return Image.open(MASTER).convert("RGBA")
    return _draw_fallback()


def _png_bytes(image) -> bytes:
    buf = io.BytesIO()
    image.save(buf, format="PNG")
    return buf.getvalue()


def write_icns(path: Path, pngs: dict[int, bytes]) -> None:
    chunks = []
    for size, ostype in ICNS_TYPES.items():
        data = pngs.get(size)
        if not data:
            continue
        chunks.append(ostype.encode("ascii") + (len(data) + 8).to_bytes(4, "big") + data)
    body = b"".join(chunks)
    path.write_bytes(b"icns" + (len(body) + 8).to_bytes(4, "big") + body)


def write_svg(path: Path) -> None:
    path.write_text(
        """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512">
  <rect width="512" height="512" rx="112" fill="#0f1116"/>
  <rect x="132" y="132" width="248" height="248" rx="56" fill="#c45c26"/>
  <text x="256" y="300" text-anchor="middle" font-family="Georgia, 'Times New Roman', serif" font-size="148" font-weight="700" fill="#1b1714">SC</text>
</svg>
""",
        encoding="utf-8",
    )


def main() -> int:
    from PIL import Image

    ICONS.mkdir(parents=True, exist_ok=True)
    master = _load_master()
    if not MASTER.is_file():
        master.save(MASTER)
    resized = {}
    for size in SIZES:
        resized[size] = master.resize((size, size), Image.Resampling.LANCZOS)
    resized[512].save(ICONS / "app-icon.png")
    resized[256].save(ICONS / "app-icon-256.png")
    _draw_header_mark(32).save(ICONS / "app-icon-32.png")
    write_svg(ICONS / "app-icon.svg")
    resized[256].save(
        HERE / "app.ico",
        format="ICO",
        sizes=[(16, 16), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)],
    )
    write_icns(HERE / "app.icns", {size: _png_bytes(img) for size, img in resized.items()})
    print(f"wrote {HERE / 'app.ico'} {HERE / 'app.icns'} {ICONS / 'app-icon.png'}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
