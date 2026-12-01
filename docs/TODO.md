# First Parsec — Development Roadmap & TODO

> **Vision**: A 3D hard sci-fi orbital strategy and cross-scale space exploration game built with **Rust + Bevy 0.20**, grounded in real astronomical catalogs and observational science.  
> **Core Pillars**: One continuous 12-order-of-magnitude universe + hardcore orbital mechanics launch planning + civilization governors & automation + deep-space survival tension.

---

## Milestone 0 · Real Single-Universe Foundation (Completed)

- [x] Scaffold Bevy 0.20 project with Linux `clang` + `lld` linker and `dynamic_linking` dev profile
- [x] Load **all 119,615 real HYG v4.4 stars** in a single GPU draw call with dynamic camera-relative apparent photometry and pure additive blending
- [x] Integrate **NASA SVS 4851 (ESA Gaia DR2) 4K all-sky Milky Way panorama**, pixel-aligned in J2000 equatorial coordinates with the 3D HYG starfield
- [x] Build unified `f64` floating-origin single-universe engine (`12,000 km ↔ 2,200 ly` continuous logarithmic zoom, zero mode switching, gimbal-lock-free 360° quaternion orbit camera)
- [x] Enforce deterministic 3-stage frame pipeline (`AdvanceOrbits → UpdateCamera → SyncRender`), relative-offset planet tracking, and phase-centered power-clustered orbit sampling for zero-jitter close-ups
- [x] Add real 2K NASA-derived Solar System planet, lunar, cloud, night-light, and Cassini-division Saturn ring textures with Rayleigh atmospheric limb scattering and real cylindrical ring shadows
- [x] Implement animated boiling convective photosphere shader and real Keplerian orbits for 8 nearby star systems (Sol, Proxima Centauri, Alpha Centauri, Sirius, Barnard's Star, Epsilon Eridani, Tau Ceti, TRAPPIST-1)

---

## Milestone 1 · Visual Realism & Science-Grounded Exoplanet Art

- [ ] **Custom Science-Grounded Exoplanet Maps**: Craft bespoke 2:1 equirectangular textures guided by real JWST / VLT observations
  - [ ] **Proxima Centauri b**: Tidally locked "eyeball ocean world" (substellar open ocean + permanent cyclone eye, twilight habitable ring, frozen night-side ice cap)
  - [ ] **TRAPPIST-1b / c**: Dark low-albedo airless basalt crust (~500 K dayside per JWST thermal emission data) with subtle glowing fissures
  - [ ] **TRAPPIST-1e / f**: Temperate tidally locked archipelago & icy outer habitable-zone worlds
  - [ ] **Epsilon Eridani b (AEgir)**: Young deep-amber banded gas giant embedded in a faint debris disk
  - [ ] **Barnard b & Tau Ceti system**: Differentiated terrains matched to measured insolation and orbital eccentricity
- [ ] **Observed vs. Speculative Telemetry**: Clearly distinguish measured astronomical data (mass, semi-major axis, period, spectral findings) from science-based artistic extrapolation in the HUD
- [ ] **Optical Exposure & Limiting Magnitude Control**: SpaceEngine-style real-time exposure toggle to shift smoothly between naked-eye restraint and deep long-exposure 119k-star fields
- [ ] **True 3D Volumetric Nebulae**: Place major deep-sky nebulae (Orion M42, Pleiades M45, Carina) at their real 3D light-year coordinates
- [ ] **Normal / Bump Mapping & Stellar Flare Aurorae**: Add surface relief lighting on rocky worlds and polar aurorae on close-in red-dwarf planets
- [ ] **Full Trinary Architecture for Alpha Centauri**: Refine spatial & orbital visualization of Alpha Centauri A, B, and Proxima Centauri

---

## Milestone 2 · Era I: Orbital Launch Command & Hardcore Mechanics

- [ ] **Orbital Maneuver Planner**: Place and drag maneuver nodes along planetary orbits with real-time gravity-curved trajectory preview and target Closest Approach markers
- [ ] **Delta-v Budgets & Launch Windows**: Implement Tsiolkovsky rocket equation constraints, Hohmann transfers, and gravity assists
- [ ] **Probe & Station Gameplay Loop**: Launch science probes and relay satellites to the Moon, Mars, and Asteroid Belt to establish the core `plan → launch → capture → survey/mine → build` loop
- [ ] **Asteroid Belt & Early Resource Nodes**: Add Ceres, Vesta, and representative near-Earth / main-belt mining targets

---

## Milestone 3 · Era II: Cross-Scale Expansion & Civilization Governors

- [ ] **Appointable Governors & Mission Directors**: Assign personnel to automate proven mining and logistics routes so the player stays focused on frontier expansion
- [ ] **Faction Ideologies & Internal Tension**: Give governors distinct doctrines (cautious, expansionist, concealment, escapist) that shape crisis decisions
- [ ] **Propulsion & Energy Progression**: Chemical → nuclear thermal/pulse → fusion → Dyson swarm prototypes → relativistic interstellar probes
- [ ] **Civilization Chronicle Log**: Record multi-century milestones in an understated, objective astronomical chronicle

---

## Milestone 4 · Era III: Crossing the First Parsec

- [ ] **First Interstellar Expedition**: Cross 4.23 ly to Alpha/Proxima Centauri under real travel durations and **speed-of-light communication delay**
- [ ] **Energy Signature vs. Concealment Tension**: Balance high-output stellar harvesting and broad-beam transmissions against deep-space detection risk
- [ ] **Light-Cone Signals & Deep-Space Events**: Expanding light-speed broadcast shells, intercepted anomalies, and high-stakes contact dilemmas
- [ ] **Ambient Soundscape**: Minimalist deep-space low-frequency ambience and restrained aerospace UI audio

---

## Engineering Notes

- [ ] Keep all lore, factions, and terminology original hard sci-fi (public astronomical data and physics are free; avoid copyrighted novel-specific proper nouns)
- [ ] If repository size grows with future bespoke 4K exoplanet textures, evaluate moving large binary texture packs to Git LFS or release artifacts
