# First Parsec

A 3D hard sci-fi orbital strategy and cross-scale space exploration game built with **Rust + Bevy 0.20**, grounded in real astronomical star catalog data and custom WESL space shaders.

## Current Milestone: SpaceEngine-Class Real Universe

- **119,615 real stars** from **HYG v4.4** rendered in a **single GPU draw call** via a custom optical point-sprite shader (`assets/shaders/starfield.wesl`): real inverse-square apparent photometry from the camera's current 3D position, incandescent white-hot cores, true B-V Planckian blackbody spectral halos, and subtle 4-point diffraction spikes on bright stars.
- **Astronomically tilted Milky Way skybox** (`assets/shaders/milky_way.wesl`): true 62.87° J2000 equatorial-to-galactic transform, warm Sagittarius Galactic Core bulge, dark Great Rift dust lanes, and the Large & Small Magellanic Clouds.
- **Dual-scale Star System View** (`Enter` to dive in / `Esc` to return):
  - Animated boiling convective **3D photosphere** with Eddington limb darkening (`assets/shaders/photosphere.wesl`) + additive coronal streamers (`assets/shaders/corona.wesl`).
  - Real planetary & binary systems with **Keplerian elliptical orbits**: **Solar System** (Mercury–Neptune + Earth's Moon + Saturn/Uranus rings), **Proxima Centauri** (`d`, `b`), **Alpha Centauri** (A + B eccentric binary), **Sirius** (A + B white dwarf), **Barnard's Star** (`b`), **Epsilon Eridani** (`AEgir`), **Tau Ceti** (`g, h, e, f`), and **TRAPPIST-1** (all 7 resonant terrestrial worlds).
  - The 119,615-star background shifts to the **exact real astronomical sky** as seen from whichever star you visit.

## Running

```bash
cargo run
```

## Controls

### Interstellar Galaxy View
- **Left-Drag**: Orbit around focus
- **Right-Drag / WASD + Q/E**: Free pan
- **Mouse Wheel**: Logarithmic zoom (`0.45 ly` → `1,800 ly`)
- **Left-Click**: Select any of 4,082 nearby/landmark stars for real telemetry
- **`Enter` / `I`**: Dive into the selected star's 3D planetary system
- **`F`**: Fly smoothly to the selected star
- **`Tab`**: Cycle through famous real landmarks (`Sol`, `Proxima Centauri`, `Alpha Centauri`, `Sirius`, `TRAPPIST-1`, `Vega`, `Arcturus`, `Betelgeuse`, etc.)
- **`G`**: Toggle tactical distance rings (`1 pc`, `10`, `25`, `50`, `100`, `250 ly`) — off by default
- **`L`**: Toggle landmark labels
- **`R`**: Return to Sol

### Star System View
- **Click Planet / Companion**: Inspect real orbital telemetry
- **`F`**: Lock camera onto and follow the selected orbiting body
- **`Space`**: Pause / resume orbital simulation
- **`[` / `]`** (or `-` / `+`): Slow down / speed up Time Warp
- **`G`**: Toggle Keplerian orbital ellipses
- **`Esc`**: Soar back out to the 119,615-star Milky Way
