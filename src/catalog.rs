use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use bevy::prelude::*;
use serde::Deserialize;

/// Compact binary record from `assets/data/hyg_full.bin` (all 119,615 real HYG v4.4 stars).
#[derive(Debug, Clone, Copy)]
pub struct FullStarSample {
    pub world_pos: Vec3,
    /// Absolute magnitude, or `100.0 + apparent_mag` if parallax is unknown.
    pub encoded_absmag: f32,
    pub ci: f32,
    pub apparent_mag: f32,
}

/// Interactive nearby / bright landmark star parsed from `assets/data/nearby_stars.csv`.
#[derive(Debug, Clone, Deserialize)]
pub struct NearbyStarRecord {
    pub id: u32,
    pub name: String,
    pub proper: String,
    pub gl: String,
    pub bf: String,
    pub hip: String,
    pub con: String,
    pub dist_ly: f32,
    pub dist_pc: f32,
    pub x_ly: f32,
    pub y_ly: f32,
    pub z_ly: f32,
    pub absmag: f32,
    pub mag: f32,
    pub lum: f32,
    pub spect: String,
    pub ci: f32,
}

#[derive(Resource, Debug)]
pub struct StarCatalog {
    pub full_stars: Vec<FullStarSample>,
    pub nearby: Vec<NearbyStarRecord>,
}

/// Component attached to every interactive 3D pickable star entity (within 100 ly + bright landmarks).
#[derive(Component, Debug, Clone)]
pub struct StarData {
    pub id: u32,
    pub name: String,
    pub proper: String,
    pub gl: String,
    pub bf: String,
    pub hip: String,
    pub con: String,
    pub dist_ly: f32,
    pub dist_pc: f32,
    pub equatorial_ly: Vec3,
    pub world_pos: Vec3,
    pub absmag: f32,
    pub mag: f32,
    pub lum: f32,
    pub spect: String,
    pub ci: f32,
    pub temp_kelvin: f32,
}

/// Marker for notable real stars that get floating labels & Tab-cycling.
#[derive(Component)]
pub struct LandmarkStar;

pub struct CatalogPlugin;

impl Plugin for CatalogPlugin {
    fn build(&self, app: &mut App) {
        let catalog = load_catalog().expect("Failed to load HYG v4.4 star catalog from assets/data");
        info!(
            "Loaded HYG v4.4 real star catalog: {} full GPU stars, {} interactive nearby/landmark stars",
            catalog.full_stars.len(),
            catalog.nearby.len()
        );
        app.insert_resource(catalog);
    }
}

fn resolve_data_file(filename: &str) -> PathBuf {
    let relative = Path::new("assets").join("data").join(filename);
    if relative.exists() {
        return relative;
    }
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("assets")
        .join("data")
        .join(filename)
}

pub fn load_catalog() -> Result<StarCatalog, Box<dyn std::error::Error>> {
    let bin_path = resolve_data_file("hyg_full.bin");
    let mut bin_file = File::open(&bin_path)?;
    let mut buf = Vec::new();
    bin_file.read_to_end(&mut buf)?;

    if buf.len() < 4 {
        return Err("hyg_full.bin is truncated".into());
    }
    let count = u32::from_le_bytes(buf[0..4].try_into()?) as usize;
    let mut full_stars = Vec::with_capacity(count);
    let mut offset = 4;
    for _ in 0..count {
        if offset + 24 > buf.len() {
            break;
        }
        let x = f32::from_le_bytes(buf[offset..offset + 4].try_into()?);
        let y = f32::from_le_bytes(buf[offset + 4..offset + 8].try_into()?);
        let z = f32::from_le_bytes(buf[offset + 8..offset + 12].try_into()?);
        let encoded_absmag = f32::from_le_bytes(buf[offset + 12..offset + 16].try_into()?);
        let ci = f32::from_le_bytes(buf[offset + 16..offset + 20].try_into()?);
        let apparent_mag = f32::from_le_bytes(buf[offset + 20..offset + 24].try_into()?);
        offset += 24;

        full_stars.push(FullStarSample {
            world_pos: Vec3::new(x, y, z),
            encoded_absmag,
            ci,
            apparent_mag,
        });
    }

    let nearby_path = resolve_data_file("nearby_stars.csv");
    let mut nearby = Vec::with_capacity(4200);
    let mut rdr = csv::Reader::from_path(&nearby_path)?;
    for row in rdr.deserialize::<NearbyStarRecord>() {
        nearby.push(row?);
    }

    Ok(StarCatalog { full_stars, nearby })
}

/// Converts J2000 equatorial Cartesian coordinates `(x, y, z)` to Bevy Y-up (`+Y` = Celestial North).
pub fn equatorial_to_bevy(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, z, -y)
}

/// Estimates stellar surface temperature (K) from B-V color index (Ballesteros 2012).
pub fn bv_to_kelvin(bv: f32) -> f32 {
    let bv = bv.clamp(-0.4, 2.2);
    let t = 4600.0 * (1.0 / (0.92 * bv + 1.7) + 1.0 / (0.92 * bv + 0.62));
    t.clamp(1900.0, 32000.0)
}

/// Natural Planckian blackbody RGB color in linear space.
pub fn kelvin_to_linear_rgb(kelvin: f32) -> LinearRgba {
    let temp = (kelvin / 100.0).clamp(18.0, 350.0);

    let r = if temp <= 66.0 {
        1.0
    } else {
        (1.292936 * (temp - 60.0).powf(-0.13320476)).clamp(0.0, 1.0)
    };

    let g = if temp <= 66.0 {
        (0.39008157 * temp.ln() - 0.63184144).clamp(0.0, 1.0)
    } else {
        (1.1298909 * (temp - 60.0).powf(-0.07551485)).clamp(0.0, 1.0)
    };

    let b = if temp >= 66.0 {
        1.0
    } else if temp <= 19.0 {
        0.0
    } else {
        (0.54320679 * (temp - 10.0).ln() - 1.19625408).clamp(0.0, 1.0)
    };

    Color::srgb(r, g, b).to_linear()
}

/// Famous real stars highlighted with optional labels & Tab-navigation.
pub fn is_notable_landmark(rec: &NearbyStarRecord) -> bool {
    matches!(
        rec.proper.as_str(),
        "Sol"
            | "Proxima Centauri"
            | "Rigil Kentaurus"
            | "Barnard's Star"
            | "Sirius"
            | "Ran"
            | "Procyon"
            | "Altair"
            | "Vega"
            | "Fomalhaut"
            | "Pollux"
            | "Arcturus"
            | "TRAPPIST-1"
            | "Capella"
            | "Aldebaran"
            | "Betelgeuse"
            | "Rigel"
            | "Polaris"
            | "Antares"
            | "Deneb"
    ) || matches!(rec.bf.as_str(), "52Tau Cet" | "61    Cyg")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_full_119k_hyg_catalog_accurately() {
        let catalog = load_catalog().expect("Full HYG catalog must load");
        assert!(
            catalog.full_stars.len() > 115_000,
            "Expected >115k real stars, got {}",
            catalog.full_stars.len()
        );
        assert!(
            catalog.nearby.len() > 4_000,
            "Expected >4k interactive stars, got {}",
            catalog.nearby.len()
        );

        let sol = catalog.nearby.iter().find(|s| s.id == 0).expect("Sol missing");
        assert_eq!(sol.dist_ly, 0.0);

        let proxima = catalog
            .nearby
            .iter()
            .find(|s| s.proper == "Proxima Centauri")
            .expect("Proxima Centauri missing");
        assert!((proxima.dist_ly - 4.23).abs() < 0.05);

        let trappist = catalog
            .nearby
            .iter()
            .find(|s| s.proper == "TRAPPIST-1")
            .expect("TRAPPIST-1 missing");
        assert!((trappist.dist_ly - 40.66).abs() < 0.1);

        assert!(bv_to_kelvin(0.0) > 8500.0);
        assert!(bv_to_kelvin(1.8) < 3500.0);
    }

    #[test]
    fn equatorial_to_bevy_maps_north_pole_to_plus_y_and_preserves_distance() {
        let north_pole = equatorial_to_bevy(0.0, 0.0, 10.0);
        assert_eq!(north_pole, Vec3::new(0.0, 10.0, 0.0));

        let v = Vec3::new(3.2, -4.5, 6.1);
        let mapped = equatorial_to_bevy(v.x, v.y, v.z);
        assert!((mapped.length() - v.length()).abs() < 1e-5);
    }

    #[test]
    fn blackbody_rgb_tracks_temperature_spectrum() {
        let cool_red = kelvin_to_linear_rgb(2600.0);
        let solar = kelvin_to_linear_rgb(5778.0);
        let hot_blue = kelvin_to_linear_rgb(20000.0);

        assert!(cool_red.red > cool_red.blue * 5.0);
        assert!(solar.red > 0.8 && solar.green > 0.7 && solar.blue > 0.6);
        assert!(hot_blue.blue > hot_blue.red);
    }
}
