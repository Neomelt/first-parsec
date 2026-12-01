#!/usr/bin/env python3
"""Convert NASA SVS 4851 Deep Star Maps 2020 (starmap_2020_4k.exr, Public Domain)
into an astrophotography-stretched 4096x2048 sRGB PNG for Bevy's Milky Way skybox.

Data credit: NASA/Goddard Space Flight Center Scientific Visualization Studio (SVS 4851),
Gaia Data Release 2 (ESA/Gaia/DPAC), Tycho-2, and Hipparcos. Public Domain.

Usage:
    python3 scripts/process_nasa_skybox.py /tmp/starmap_2020_4k.exr
"""

import sys
from pathlib import Path

import Imath
import numpy as np
import OpenEXR
from PIL import Image


def main() -> None:
    if len(sys.argv) < 2:
        print("Usage: process_nasa_skybox.py <path-to-starmap_2020_4k.exr>", file=sys.stderr)
        sys.exit(1)

    src = Path(sys.argv[1])
    out_dir = Path(__file__).resolve().parent.parent / "assets" / "textures"
    out_dir.mkdir(parents=True, exist_ok=True)

    exr = OpenEXR.InputFile(str(src))
    dw = exr.header()["dataWindow"]
    w = dw.max.x - dw.min.x + 1
    h = dw.max.y - dw.min.y + 1
    pt = Imath.PixelType(Imath.PixelType.FLOAT)

    rgb = np.stack(
        [np.frombuffer(exr.channel(c, pt), dtype=np.float32).reshape(h, w) for c in ("R", "G", "B")],
        axis=-1,
    )
    rgb = np.clip(rgb, 0.0, None)

    # Subtle black-point subtraction so deep intergalactic space stays crisp velvet black
    # while faint galactic clouds & dark dust rifts stand out dramatically.
    rgb = np.clip(rgb - 0.0022, 0.0, None)

    # Classic astrophotography asinh stretch (Lupton et al.) preserves true star/dust colors
    # while lifting the Milky Way's intricate dust lanes & faint nebulae.
    stretch_k = 14.0
    lum = 0.2126 * rgb[:, :, 0] + 0.7152 * rgb[:, :, 1] + 0.0722 * rgb[:, :, 2]
    scaled_lum = np.arcsinh(lum * stretch_k) / np.arcsinh(stretch_k)
    gain = np.where(lum > 1e-6, scaled_lum / np.maximum(lum, 1e-6), 0.0)
    stretched = rgb * gain[:, :, None]

    # Gentle exposure curve & natural saturation lift (warm golden core, blue-silver arms, brown dust)
    stretched = np.clip(stretched * 1.12, 0.0, 1.0)
    out_lum = (
        0.2126 * stretched[:, :, 0]
        + 0.7152 * stretched[:, :, 1]
        + 0.0722 * stretched[:, :, 2]
    )[:, :, None]
    saturated = out_lum + (stretched - out_lum) * 1.24
    saturated = np.clip(saturated, 0.0, 1.0)

    # Encode to sRGB 8-bit PNG (Bevy decodes sRGB -> linear automatically on GPU sampling)
    srgb = np.where(
        saturated <= 0.0031308,
        saturated * 12.92,
        1.055 * np.power(np.maximum(saturated, 1e-6), 1.0 / 2.4) - 0.055,
    )
    img_u8 = np.clip(np.round(srgb * 255.0), 0, 255).astype(np.uint8)

    out_path = out_dir / "milky_way_gaia_4k.png"
    Image.fromarray(img_u8, mode="RGB").save(out_path, optimize=True)
    print(f"Saved real NASA Gaia 4K Milky Way skybox ({w}x{h}, {out_path.stat().st_size / 1e6:.2f} MB) -> {out_path}")


if __name__ == "__main__":
    main()
