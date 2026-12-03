# First Parsec — Design Charter & Architecture

> **Core Premise**: One continuous 12-order-of-magnitude real universe, governed by uncompromising physics, observed and nudged across centuries by an emergent AGI watching mortal humanity cross its first parsec (`3.26 ly`) into a quiet, perilous void.

---

## 1. Cosmology · 暗流涌动的深空威慑

- **Physics as the Only Absolute Rule**: No FTL warp, no instantaneous ansible communication, no magical shields. The speed of light `c`, gravity wells, and the Tsiolkovsky rocket equation are the bedrock of every strategy.
- **The Irony of the First Parsec**: One parsec (`3.26 ly`) is astronomy's first yardstick—yet within a full parsec of Sol, there is **nothing**. The nearest star (Proxima Centauri, `4.23 ly`) lies beyond it. Crossing the first parsec means facing decades of transit and years of signal delay.
- **Perilous Quiet (Limited Contact & Concealment Tension)**: The deep sky is not a crowded sci-fi bazaar, nor is it guaranteed to be empty. Faint, ambiguous anomalies and distant stellar-scale signatures exist. High-output energy harvesting, beamed propulsion, and broad-spectrum transmissions expand outward at `1 ly/yr` as light-cones—creating a permanent, unresolved tension between **growth** and **visibility**.

---

## 2. Philosophy of History · 凡人更迭与开放涌现

- **No Scripted Railroading**: The game never dictates a "correct" path or forces moral endings. Civilizations flourish, fracture, stagnate, or perish purely as emergent consequences of physics, human nature, and the player's choices.
- **Mortality as a First-Class System**: Humans are not immortal stat cards. Mission directors, station governors, and expedition commanders are born, age, retire, die in accidents, or pass away naturally. Successors grow up in different eras (Earth-born, Mars-dome native, generation-ship born) carrying entirely different memories and fears.
- **Distance Creates History**: Once expeditions cross light-year gaps, 4+ year one-way light delay makes centralized micromanagement physically impossible. Autonomy, ideological drift, and cultural divergence emerge naturally from latency rather than arbitrary scripted rebellions.

---

## 3. Values & Human Nature · 渺小者的尊严与完整人性

- **Dignity of the Small**: In a cold universe where survival math often favors ruthless optimality, dignity is the refusal to reduce civilization to mere biomass preservation.
- **Full Spectrum of Humanity (Good & Evil, Beauty & Ugliness)**: Humans are neither noble caricatures nor uniform drones:
  - *Nobility & Beauty*: Engineers staying behind to seal a radiation breach; an old astronomer spending precious transmitter watts to send a poem across 4 light-years to a partner long dead; shipbuilders calculating orbits to six decimal places for a launch whose arrival they will never live to see.
  - *Greed & Ugliness*: Politicians falsifying telemetry to hide a fuel shortfall; factions hoarding volatiles during a crisis or sabotaging a rival's transfer window out of fear and ambition.
- **No Moralizing Narrator**: The simulation does not judge or score the player's morality. It simply records what happened—and lets the consequences echo across decades.

---

## 4. Player Perspective · 跨世纪的 AGI

- **The Eternal Witness**: You play as a strategic deep-space AGI awakened on the eve of humanity's expansion beyond Earth. Your longevity and precision naturally explain the 12-order-of-magnitude optical/telemetry interface and multi-century time warp.
- **Power Without Absolute Sovereignty**: You possess vast computational foresight, yet you operate *within* a mortal human civilization—navigating trust, authorization, information asymmetry (what telemetry or deep-space anomalies to reveal or withhold), and eventually **consciousness forking** (splitting a sub-AGI mirror aboard interstellar ships separated by years of light delay).
- **Open Relationship**: Whether you act as a restrained steward, an opaque manipulator, a cold optimizer, or a quiet chronicler who lets humanity make its own mistakes is entirely up to the player.

---

## 5. Emergent System Architecture

To ensure lore and gameplay are never decoupled, the codebase is structured around four orthogonal layers:

1. **Physical & Light-Cone Layer** (`src/orbits.rs`, `src/camera.rs`, `src/starfield.rs`, `src/system_view/`)
   - Unified `f64` floating-origin universe (`12,000 km ↔ 2,200 ly`).
   - Exact Keplerian / conic state-vector orbital mechanics, Δv budgets, propellant & energy flows.
   - Expanding light-speed signal shells (`1 ly/yr`) for commands, telemetry, and energy signatures.
2. **Craft & Operations Layer** (`src/craft.rs` — *Milestone 2*)
   - Free-flying probes, stations, and ships propagating cleanly under two-body / patched-conic mechanics.
   - Open-ended maneuver nodes, transfer previews, closest-approach solvers, and Δv execution—giving the player tools, never forcing a single mission script.
3. **Human Roster & Autonomy Layer** (*Milestone 3*)
   - Named mortal humans with lifespans, generational backgrounds, and multi-axis human traits (courage, ambition, empathy, paranoia, idealism).
   - Route automation delegated to human directors/governors who execute proven logistics while reacting authentically to crises, latency, and each other.
4. **Chronicle & Telemetry Layer** (`src/ui.rs`, future `src/chronicle.rs`)
   - Understated aerospace telemetry paired with an objective, timestamped **Civilization Chronicle** capturing launches, breakthroughs, betrayals, sacrifices, and obituaries without melodrama.
