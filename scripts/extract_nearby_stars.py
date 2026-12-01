#!/usr/bin/env python3
"""Extract real astronomical datasets from HYG v4.4 CSV:
1. `assets/data/hyg_full.bin`   — All ~119,614 real stars packed as 6x f32 LE
   (x_bevy, y_bevy, z_bevy, absmag, ci, apparent_mag) for single-draw-call GPU rendering.
2. `assets/data/nearby_stars.csv` — All stars within 100 ly + bright naked-eye landmarks
   (mag <= 2.0) for interactive 3D picking, telemetry, and star-system diving.

Usage:
    python3 scripts/extract_nearby_stars.py /tmp/hyg_v44.csv.gz
"""

import csv
import gzip
import math
import struct
import sys
from pathlib import Path

PC_TO_LY = 3.261563777
NEARBY_RADIUS_LY = 100.0
BRIGHT_LANDMARK_MAG = 2.0
MAX_3D_LY = 5200.0
FAR_SHELL_LY = 5800.0


def best_display_name(row: dict[str, str]) -> str:
    proper = (row.get("proper") or "").strip()
    if proper:
        return proper
    bf = (row.get("bf") or "").strip()
    if bf:
        return bf
    gl = (row.get("gl") or "").strip()
    if gl:
        return gl
    hip = (row.get("hip") or "").strip()
    if hip:
        return f"HIP {hip}"
    hd = (row.get("hd") or "").strip()
    if hd:
        return f"HD {hd}"
    return f"HYG {row['id']}"


def parse_float(val: str, default: float | None = None) -> float | None:
    s = (val or "").strip()
    if not s:
        return default
    try:
        v = float(s)
        return v if math.isfinite(v) else default
    except ValueError:
        return default


def main() -> None:
    if len(sys.argv) < 2:
        print("Usage: extract_nearby_stars.py <path-to-hyg_v44.csv.gz>", file=sys.stderr)
        sys.exit(1)

    src = Path(sys.argv[1])
    out_dir = Path(__file__).resolve().parent.parent / "assets" / "data"
    out_dir.mkdir(parents=True, exist_ok=True)

    nearby_rows = []
    bin_records = bytearray()
    star_count = 0

    opener = gzip.open if src.suffix == ".gz" else open
    with opener(src, "rt", encoding="utf-8") as f:
        reader = csv.DictReader(f)
        for row in reader:
            dist_pc = parse_float(row.get("dist", ""))
            x_pc = parse_float(row.get("x", ""))
            y_pc = parse_float(row.get("y", ""))
            z_pc = parse_float(row.get("z", ""))
            mag = parse_float(row.get("mag", ""))
            absmag = parse_float(row.get("absmag", ""), 6.0)
            lum = parse_float(row.get("lum", ""), 0.1)
            ci = parse_float(row.get("ci", ""), 0.65)

            if dist_pc is None or x_pc is None or y_pc is None or z_pc is None or mag is None:
                continue

            is_sol = row["id"] == "0" or (row.get("proper") or "").strip() == "Sol"
            is_sentinel = dist_pc >= 99999.0

            if is_sol:
                x_ly, y_ly, z_ly, dist_ly, dist_pc = 0.0, 0.0, 0.0, 0.0, 0.0
            elif is_sentinel:
                # Unknown parallax: project onto outer celestial shell along true (RA, Dec) vector
                norm = math.sqrt(x_pc * x_pc + y_pc * y_pc + z_pc * z_pc)
                if norm < 1e-6:
                    continue
                x_ly = (x_pc / norm) * FAR_SHELL_LY
                y_ly = (y_pc / norm) * FAR_SHELL_LY
                z_ly = (z_pc / norm) * FAR_SHELL_LY
                dist_ly = FAR_SHELL_LY
            else:
                x_ly = x_pc * PC_TO_LY
                y_ly = y_pc * PC_TO_LY
                z_ly = z_pc * PC_TO_LY
                dist_ly = dist_pc * PC_TO_LY
                if dist_ly > MAX_3D_LY:
                    scale = MAX_3D_LY / dist_ly
                    x_ly *= scale
                    y_ly *= scale
                    z_ly *= scale

            # Equatorial (x, y, z) -> Bevy Y-up (x, z, -y) so Celestial North = +Y
            bx, by, bz = x_ly, z_ly, -y_ly
            # Negative mag_flag encodes sentinel parallax so shader uses apparent magnitude smoothly
            encoded_absmag = absmag if not is_sentinel else (100.0 + mag)
            bin_records.extend(struct.pack("<6f", bx, by, bz, encoded_absmag, ci, mag))
            star_count += 1

            # Include nearby 100 ly stars AND bright naked-eye landmarks in interactive CSV
            if (not is_sentinel and dist_ly <= NEARBY_RADIUS_LY) or (
                not is_sentinel and mag <= BRIGHT_LANDMARK_MAG
            ):
                nearby_rows.append(
                    {
                        "id": row["id"],
                        "name": best_display_name(row),
                        "proper": (row.get("proper") or "").strip(),
                        "gl": (row.get("gl") or "").strip(),
                        "bf": (row.get("bf") or "").strip(),
                        "hip": (row.get("hip") or "").strip(),
                        "con": (row.get("con") or "").strip(),
                        "dist_ly": round(dist_ly, 4),
                        "dist_pc": round(dist_pc, 4),
                        "x_ly": round(x_ly, 4),
                        "y_ly": round(y_ly, 4),
                        "z_ly": round(z_ly, 4),
                        "absmag": round(absmag, 3),
                        "mag": round(mag, 3),
                        "lum": f"{lum:.6g}",
                        "spect": (row.get("spect") or "").strip(),
                        "ci": round(ci, 3),
                    }
                )

    # Also ensure TRAPPIST-1 (Gaia DR3 verified: 40.66 ly, RA=23h06m29.3s, Dec=-05d02m29s) is present
    if not any("TRAPPIST" in r["name"].upper() for r in nearby_rows):
        ra_rad = math.radians((23 + 6 / 60 + 29.3 / 3600) * 15.0)
        dec_rad = math.radians(-(5 + 2 / 60 + 29 / 3600))
        d_ly = 40.66
        tx = d_ly * math.cos(dec_rad) * math.cos(ra_rad)
        ty = d_ly * math.cos(dec_rad) * math.sin(ra_rad)
        tz = d_ly * math.sin(dec_rad)
        bin_records.extend(struct.pack("<6f", tx, tz, -ty, 18.4, 2.05, 18.8))
        star_count += 1
        nearby_rows.append(
            {
                "id": "999001",
                "name": "TRAPPIST-1",
                "proper": "TRAPPIST-1",
                "gl": "",
                "bf": "",
                "hip": "",
                "con": "Aqr",
                "dist_ly": round(d_ly, 4),
                "dist_pc": round(d_ly / PC_TO_LY, 4),
                "x_ly": round(tx, 4),
                "y_ly": round(ty, 4),
                "z_ly": round(tz, 4),
                "absmag": 18.4,
                "mag": 18.8,
                "lum": "0.000553",
                "spect": "M8V",
                "ci": 2.05,
            }
        )

    nearby_rows.sort(key=lambda r: r["dist_ly"])

    bin_path = out_dir / "hyg_full.bin"
    with open(bin_path, "wb") as f:
        f.write(struct.pack("<I", star_count))
        f.write(bin_records)

    nearby_path = out_dir / "nearby_stars.csv"
    with open(nearby_path, "w", encoding="utf-8", newline="") as f:
        writer = csv.DictWriter(
            f,
            fieldnames=[
                "id",
                "name",
                "proper",
                "gl",
                "bf",
                "hip",
                "con",
                "dist_ly",
                "dist_pc",
                "x_ly",
                "y_ly",
                "z_ly",
                "absmag",
                "mag",
                "lum",
                "spect",
                "ci",
            ],
        )
        writer.writeheader()
        writer.writerows(nearby_rows)

    print(f"Wrote {star_count} full HYG stars ({bin_path.stat().st_size / 1e6:.2f} MB) to {bin_path}")
    print(f"Wrote {len(nearby_rows)} interactive nearby/landmark stars to {nearby_path}")


if __name__ == "__main__":
    main()
