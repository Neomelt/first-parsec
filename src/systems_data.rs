use bevy::prelude::*;

/// Confirmed real planetary / companion body definition (true astronomical AU & Earth-radii).
#[derive(Debug, Clone)]
pub struct BodySpec {
    pub name: &'static str,
    pub category: &'static str,
    /// True astronomical semi-major axis in AU.
    pub semi_major_au: f32,
    pub eccentricity: f32,
    pub inclination_deg: f32,
    /// Orbital period in Earth years.
    pub period_years: f32,
    /// Real radius in Earth radii.
    pub radius_earth: f32,
    pub color: Color,
    pub has_rings: bool,
    pub is_companion_star: bool,
    pub companion_temp_k: f32,
    pub notes: &'static str,
}

/// Returns real confirmed planetary/binary system bodies for known nearby stars,
/// or an empty list for uncharted HYG stars.
pub fn blueprint_for_star(proper: &str, bf: &str) -> Vec<BodySpec> {
    if proper == "Sol" {
        return vec![
            BodySpec {
                name: "Mercury",
                category: "Terrestrial",
                semi_major_au: 0.387,
                eccentricity: 0.205,
                inclination_deg: 7.0,
                period_years: 0.241,
                radius_earth: 0.38,
                color: Color::srgb(0.62, 0.58, 0.54),
                has_rings: false,
                is_companion_star: false,
                companion_temp_k: 0.0,
                notes: "Tidally resonant 3:2 iron-rich innermost planet",
            },
            BodySpec {
                name: "Venus",
                category: "Terrestrial",
                semi_major_au: 0.723,
                eccentricity: 0.007,
                inclination_deg: 3.4,
                period_years: 0.615,
                radius_earth: 0.95,
                color: Color::srgb(0.88, 0.78, 0.56),
                has_rings: false,
                is_companion_star: false,
                companion_temp_k: 0.0,
                notes: "Dense CO2 super-greenhouse cloud deck",
            },
            BodySpec {
                name: "Earth",
                category: "Oceanic Terrestrial (Cradle)",
                semi_major_au: 1.000,
                eccentricity: 0.017,
                inclination_deg: 0.0,
                period_years: 1.000,
                radius_earth: 1.00,
                color: Color::srgb(0.20, 0.46, 0.84),
                has_rings: false,
                is_companion_star: false,
                companion_temp_k: 0.0,
                notes: "Pale Blue Dot | Origin of humanity",
            },
            BodySpec {
                name: "Mars",
                category: "Desert Terrestrial",
                semi_major_au: 1.524,
                eccentricity: 0.093,
                inclination_deg: 1.85,
                period_years: 1.881,
                radius_earth: 0.53,
                color: Color::srgb(0.78, 0.38, 0.24),
                has_rings: false,
                is_companion_star: false,
                companion_temp_k: 0.0,
                notes: "Rust-oxide plains & Olympus Mons",
            },
            BodySpec {
                name: "Jupiter",
                category: "Gas Giant",
                semi_major_au: 5.204,
                eccentricity: 0.049,
                inclination_deg: 1.3,
                period_years: 11.86,
                radius_earth: 11.2,
                color: Color::srgb(0.82, 0.70, 0.56),
                has_rings: false,
                is_companion_star: false,
                companion_temp_k: 0.0,
                notes: "Solar system gravitational anchor",
            },
            BodySpec {
                name: "Saturn",
                category: "Ringed Gas Giant",
                semi_major_au: 9.582,
                eccentricity: 0.056,
                inclination_deg: 2.5,
                period_years: 29.45,
                radius_earth: 9.45,
                color: Color::srgb(0.86, 0.78, 0.58),
                has_rings: true,
                is_companion_star: false,
                companion_temp_k: 0.0,
                notes: "Iconic water-ice ring system & Titan",
            },
            BodySpec {
                name: "Uranus",
                category: "Ice Giant",
                semi_major_au: 19.20,
                eccentricity: 0.046,
                inclination_deg: 0.77,
                period_years: 84.02,
                radius_earth: 4.01,
                color: Color::srgb(0.58, 0.82, 0.86),
                has_rings: true,
                is_companion_star: false,
                companion_temp_k: 0.0,
                notes: "97.8 deg axial tilt | Methane-cyan ice giant",
            },
            BodySpec {
                name: "Neptune",
                category: "Ice Giant",
                semi_major_au: 30.05,
                eccentricity: 0.009,
                inclination_deg: 1.77,
                period_years: 164.8,
                radius_earth: 3.88,
                color: Color::srgb(0.24, 0.42, 0.88),
                has_rings: false,
                is_companion_star: false,
                companion_temp_k: 0.0,
                notes: "Supersonic winds at edge of the Kuiper Belt",
            },
        ];
    }

    if proper == "Proxima Centauri" {
        return vec![
            BodySpec {
                name: "Proxima Centauri d",
                category: "Sub-Earth Terrestrial",
                semi_major_au: 0.0289,
                eccentricity: 0.04,
                inclination_deg: 2.0,
                period_years: 0.014,
                radius_earth: 0.81,
                color: Color::srgb(0.56, 0.44, 0.38),
                has_rings: false,
                is_companion_star: false,
                companion_temp_k: 0.0,
                notes: "Ultra-close 5.1-day orbit | 0.26 Earth masses",
            },
            BodySpec {
                name: "Proxima Centauri b",
                category: "Habitable-Zone Terrestrial",
                semi_major_au: 0.0486,
                eccentricity: 0.02,
                inclination_deg: 0.5,
                period_years: 0.0306,
                radius_earth: 1.07,
                color: Color::srgb(0.46, 0.52, 0.62),
                has_rings: false,
                is_companion_star: false,
                companion_temp_k: 0.0,
                notes: "Nearest known exoplanet | 11.2-day HZ orbit, tidally locked",
            },
        ];
    }

    if proper == "Rigil Kentaurus" || proper == "Toliman" {
        return vec![BodySpec {
            name: "Alpha Centauri B (Toliman)",
            category: "K1V Companion Star",
            semi_major_au: 23.4,
            eccentricity: 0.518,
            inclination_deg: 12.0,
            period_years: 79.91,
            radius_earth: 94.0,
            color: Color::srgb(1.0, 0.80, 0.52),
            has_rings: false,
            is_companion_star: true,
            companion_temp_k: 5260.0,
            notes: "79.9-yr eccentric binary companion (11.2 - 35.6 AU separation)",
        }];
    }

    if proper == "Sirius" {
        return vec![BodySpec {
            name: "Sirius B",
            category: "DA2 White Dwarf",
            semi_major_au: 19.8,
            eccentricity: 0.591,
            inclination_deg: 16.0,
            period_years: 50.13,
            radius_earth: 0.92,
            color: Color::srgb(0.75, 0.88, 1.0),
            has_rings: false,
            is_companion_star: true,
            companion_temp_k: 25000.0,
            notes: "Earth-sized degenerate stellar remnant with ~1.02 solar masses",
        }];
    }

    if proper == "TRAPPIST-1" {
        return vec![
            BodySpec {
                name: "TRAPPIST-1 b",
                category: "Hot Terrestrial",
                semi_major_au: 0.0115,
                eccentricity: 0.006,
                inclination_deg: 0.3,
                period_years: 0.0041,
                radius_earth: 1.12,
                color: Color::srgb(0.74, 0.42, 0.30),
                has_rings: false,
                is_companion_star: false,
                companion_temp_k: 0.0,
                notes: "1.51-day orbit | JWST confirmed airless dark rock",
            },
            BodySpec {
                name: "TRAPPIST-1 c",
                category: "Warm Terrestrial",
                semi_major_au: 0.0158,
                eccentricity: 0.006,
                inclination_deg: 0.2,
                period_years: 0.0066,
                radius_earth: 1.10,
                color: Color::srgb(0.68, 0.56, 0.46),
                has_rings: false,
                is_companion_star: false,
                companion_temp_k: 0.0,
                notes: "2.42-day resonant orbit",
            },
            BodySpec {
                name: "TRAPPIST-1 d",
                category: "Temperate Sub-Earth",
                semi_major_au: 0.0223,
                eccentricity: 0.008,
                inclination_deg: 0.1,
                period_years: 0.0111,
                radius_earth: 0.79,
                color: Color::srgb(0.55, 0.64, 0.62),
                has_rings: false,
                is_companion_star: false,
                companion_temp_k: 0.0,
                notes: "4.05-day orbit near inner HZ boundary",
            },
            BodySpec {
                name: "TRAPPIST-1 e",
                category: "Habitable-Zone Terrestrial",
                semi_major_au: 0.0293,
                eccentricity: 0.005,
                inclination_deg: 0.1,
                period_years: 0.0167,
                radius_earth: 0.92,
                color: Color::srgb(0.26, 0.52, 0.78),
                has_rings: false,
                is_companion_star: false,
                companion_temp_k: 0.0,
                notes: "Prime habitable-zone candidate | 6.10-day orbit",
            },
            BodySpec {
                name: "TRAPPIST-1 f",
                category: "Oceanic / Ice HZ World",
                semi_major_au: 0.0385,
                eccentricity: 0.010,
                inclination_deg: 0.2,
                period_years: 0.0252,
                radius_earth: 1.05,
                color: Color::srgb(0.42, 0.62, 0.76),
                has_rings: false,
                is_companion_star: false,
                companion_temp_k: 0.0,
                notes: "9.21-day orbit | Likely volatile-rich",
            },
            BodySpec {
                name: "TRAPPIST-1 g",
                category: "Outer HZ Super-Earth",
                semi_major_au: 0.0468,
                eccentricity: 0.002,
                inclination_deg: 0.1,
                period_years: 0.0338,
                radius_earth: 1.13,
                color: Color::srgb(0.56, 0.68, 0.78),
                has_rings: false,
                is_companion_star: false,
                companion_temp_k: 0.0,
                notes: "12.35-day orbit | Largest planet in system",
            },
            BodySpec {
                name: "TRAPPIST-1 h",
                category: "Frozen Outer World",
                semi_major_au: 0.0619,
                eccentricity: 0.006,
                inclination_deg: 0.3,
                period_years: 0.0514,
                radius_earth: 0.76,
                color: Color::srgb(0.68, 0.76, 0.84),
                has_rings: false,
                is_companion_star: false,
                companion_temp_k: 0.0,
                notes: "18.77-day orbit beyond the snow line",
            },
        ];
    }

    if proper == "Ran" {
        return vec![BodySpec {
            name: "AEgir (Eps Eri b)",
            category: "Jupiter-like Gas Giant",
            semi_major_au: 3.53,
            eccentricity: 0.07,
            inclination_deg: 3.0,
            period_years: 7.37,
            radius_earth: 10.5,
            color: Color::srgb(0.76, 0.64, 0.50),
            has_rings: true,
            is_companion_star: false,
            companion_temp_k: 0.0,
            notes: "7.37-yr orbit inside young dusty asteroid belts",
        }];
    }

    if bf == "52Tau Cet" {
        return vec![
            BodySpec {
                name: "Tau Ceti g",
                category: "Hot Super-Earth",
                semi_major_au: 0.133,
                eccentricity: 0.06,
                inclination_deg: 1.5,
                period_years: 0.055,
                radius_earth: 1.2,
                color: Color::srgb(0.72, 0.54, 0.42),
                has_rings: false,
                is_companion_star: false,
                companion_temp_k: 0.0,
                notes: "20-day inner orbit",
            },
            BodySpec {
                name: "Tau Ceti h",
                category: "Warm Super-Earth",
                semi_major_au: 0.243,
                eccentricity: 0.23,
                inclination_deg: 2.0,
                period_years: 0.135,
                radius_earth: 1.25,
                color: Color::srgb(0.78, 0.68, 0.52),
                has_rings: false,
                is_companion_star: false,
                companion_temp_k: 0.0,
                notes: "49.4-day eccentric orbit",
            },
            BodySpec {
                name: "Tau Ceti e",
                category: "Inner-HZ Super-Earth",
                semi_major_au: 0.538,
                eccentricity: 0.18,
                inclination_deg: 1.0,
                period_years: 0.446,
                radius_earth: 1.6,
                color: Color::srgb(0.45, 0.58, 0.72),
                has_rings: false,
                is_companion_star: false,
                companion_temp_k: 0.0,
                notes: "162.9-day orbit near inner habitable edge",
            },
            BodySpec {
                name: "Tau Ceti f",
                category: "Outer-HZ Super-Earth",
                semi_major_au: 1.334,
                eccentricity: 0.16,
                inclination_deg: 1.8,
                period_years: 1.74,
                radius_earth: 1.7,
                color: Color::srgb(0.62, 0.74, 0.84),
                has_rings: false,
                is_companion_star: false,
                companion_temp_k: 0.0,
                notes: "636-day orbit near outer habitable edge",
            },
        ];
    }

    if proper == "Barnard's Star" {
        return vec![BodySpec {
            name: "Barnard b",
            category: "Sub-Earth Terrestrial",
            semi_major_au: 0.0229,
            eccentricity: 0.03,
            inclination_deg: 1.0,
            period_years: 0.0086,
            radius_earth: 0.76,
            color: Color::srgb(0.62, 0.48, 0.40),
            has_rings: false,
            is_companion_star: false,
            companion_temp_k: 0.0,
            notes: "Confirmed 2024 (VLT/ESPRESSO) | 3.15-day orbit",
        }];
    }

    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_nearby_systems_have_valid_physical_parameters() {
        let cases = [
            ("Sol", "", 8),
            ("Proxima Centauri", "", 2),
            ("Rigil Kentaurus", "", 1),
            ("Sirius", "", 1),
            ("TRAPPIST-1", "", 7),
            ("Ran", "", 1),
            ("", "52Tau Cet", 4),
            ("Barnard's Star", "", 1),
        ];

        for (proper, bf, expected_count) in cases {
            let bodies = blueprint_for_star(proper, bf);
            assert_eq!(bodies.len(), expected_count, "mismatch for {proper}/{bf}");
            for b in bodies {
                assert!(b.semi_major_au > 0.0, "{} semi_major_au", b.name);
                assert!(
                    (0.0..1.0).contains(&b.eccentricity),
                    "{} eccentricity",
                    b.name
                );
                assert!(b.period_years > 0.0, "{} period_years", b.name);
                assert!(b.radius_earth > 0.0, "{} radius_earth", b.name);
            }
        }

        assert!(blueprint_for_star("Vega", "").is_empty());
    }
}
