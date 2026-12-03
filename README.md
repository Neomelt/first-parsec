# First Parsec

A 3D hard sci-fi orbital strategy and cross-scale space exploration game built with **Rust + Bevy 0.20**, grounded in real astronomical star catalog data and custom WESL space shaders.

## Current Milestone: Unified Real Universe (`12,000 km ↔ 2,200 ly`)

- **Unified `f64` floating-origin single universe**: Zero mode switching — zoom continuously across 12 orders of magnitude from planetary close-ups (`12,000 km`) out to the Local Arm (`2,200 ly`) with a gimbal-lock-free 360° quaternion orbit camera and deterministic 3-stage frame pipeline (`AdvanceOrbits → UpdateCamera → SyncRender`).
- **119,615 real stars** from **HYG v4.4** rendered in a **single GPU draw call** via a custom optical point-sprite shader (`assets/shaders/starfield.wesl`): real inverse-square apparent photometry from the camera's current 3D position, incandescent white-hot cores, true B-V Planckian blackbody spectral halos, and 4-point diffraction spikes on bright stars.
- **NASA SVS 4851 (ESA Gaia DR2) 4K Milky Way skybox** (`assets/shaders/milky_way.wesl`): pixel-aligned in J2000 equatorial coordinates with the 3D HYG starfield.
- **Always-alive planetary & binary systems with real physical scale & Keplerian orbits**:
  - Animated boiling convective **3D photosphere** with Eddington limb darkening (`assets/shaders/photosphere.wesl`) + additive coronal streamers (`assets/shaders/corona.wesl`) for any star you approach.
  - Real 2K NASA-derived Solar System planet, lunar, cloud, night-light, and Cassini-division Saturn ring textures with Rayleigh atmospheric limb scattering and live cylindrical ring shadows.
  - Confirmed nearby systems: **Solar System** (Mercury–Neptune + Earth's Moon + Saturn/Uranus rings), **Proxima Centauri** (`d`, `b`), **Alpha Centauri** (A + B eccentric binary), **Sirius** (A + B white dwarf), **Barnard's Star** (`b`), **Epsilon Eridani** (`AEgir`), **Tau Ceti** (`g, h, e, f`), and **TRAPPIST-1** (all 7 resonant terrestrial worlds).

## Running & Testing

```bash
cargo run
cargo test
```

## Controls

- **Left-Drag**: 360° quaternion orbit around focus
- **Right-Drag / WASD + Q/E**: Free pan across current scale
- **Mouse Wheel**: Continuous logarithmic zoom (`12,000 km` ↔ `2,200 ly`)
- **Left-Click**: Select any of 4,082 nearby/landmark stars or visible planets/moons for real telemetry
- **Double-Click** or **`F` / `Enter`**: Glide smoothly into the selected star system (~18 AU) or lock onto and track the selected orbiting planet/moon
- **`Esc`**: Pull back to interstellar neighborhood overview (~12+ ly)
- **`Tab`**: Cycle through famous real landmarks (`Sol`, `Proxima Centauri`, `Alpha Centauri`, `Sirius`, `TRAPPIST-1`, `Vega`, `Arcturus`, `Betelgeuse`, etc.)
- **`Space`**: Pause / resume orbital simulation
- **`[` / `]`** (or **`-` / `+`**): Slow down / speed up Time Warp
- **`G`**: Toggle interstellar distance rings (`1 pc`, `10–250 ly`) and Keplerian orbital ellipses
- **`L`**: Toggle star and planet floating labels
- **`R`**: Return smoothly to Sol
