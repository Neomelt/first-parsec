// Orbital mechanics foundation: Keplerian propagation is used live by `system_view`,
// while state-vector conversion and Hohmann transfer primitives are pre-tested for Milestone 2.
#![allow(dead_code)]

use std::f64::consts::{PI, TAU};

use bevy::math::{DVec3, Vec3};

use crate::camera::{AU_IN_LY, KM_IN_LY};

/// Solar standard gravitational parameter in `AU^3 / yr^2`: `mu = 4 * pi^2`.
pub const MU_SUN_AU3_PER_YR2: f64 = 4.0 * PI * PI;

/// Seconds per Julian year (`365.25 * 86400`).
pub const SECONDS_PER_JULIAN_YEAR: f64 = 31_557_600.0;

/// Astronomical Unit in kilometers (exact IAU 2012 definition).
pub const AU_IN_KM: f64 = 149_597_870.7;

/// Conversion factor from `AU / yr` to `km / s`.
pub const AU_PER_YEAR_TO_KM_S: f64 = AU_IN_KM / SECONDS_PER_JULIAN_YEAR;

/// Keplerian orbital elements for an elliptical two-body orbit in Bevy Y-up coordinates
/// (`XZ` reference plane, `+Y` orbital north).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KeplerElements {
    /// Semi-major axis in AU.
    pub semi_major_au: f64,
    /// Orbital eccentricity (`0 <= e < 1`).
    pub eccentricity: f64,
    /// Orbital inclination relative to reference plane, in radians.
    pub inclination_rad: f64,
    /// Longitude of the ascending node (Omega), in radians.
    pub lan_rad: f64,
    /// Argument of periapsis (omega), in radians.
    pub arg_periapsis_rad: f64,
    /// Orbital period in Julian years.
    pub period_years: f64,
    /// Mean anomaly at `t = 0`, in radians.
    pub phase_offset: f64,
}

impl KeplerElements {
    pub fn simple(
        semi_major_au: f64,
        eccentricity: f64,
        inclination_rad: f64,
        period_years: f64,
        phase_offset: f64,
    ) -> Self {
        Self {
            semi_major_au,
            eccentricity,
            inclination_rad,
            lan_rad: 0.0,
            arg_periapsis_rad: 0.0,
            period_years,
            phase_offset,
        }
    }
}

/// Instantaneous two-body state vector in AU and AU/yr (Bevy Y-up frame).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StateVector {
    pub pos_au: DVec3,
    pub vel_au_per_year: DVec3,
}

/// Classical conic orbital elements recovered from a `(r, v)` state vector.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConicElements {
    pub semi_major_au: f64,
    pub eccentricity: f64,
    pub inclination_rad: f64,
    pub lan_rad: f64,
    pub arg_periapsis_rad: f64,
    pub true_anomaly_rad: f64,
    pub period_years: Option<f64>,
}

/// Result of a coplanar circular Hohmann transfer between radii `r1` and `r2`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HohmannTransfer {
    pub dv1_au_per_year: f64,
    pub dv2_au_per_year: f64,
    pub total_dv_au_per_year: f64,
    pub transfer_time_years: f64,
}

impl HohmannTransfer {
    pub fn total_dv_km_s(&self) -> f64 {
        self.total_dv_au_per_year * AU_PER_YEAR_TO_KM_S
    }
}

/// Solves Kepler's equation `M = E - e * sin(E)` for eccentric anomaly `E` (radians)
/// using Newton-Raphson iteration on a wrapped principal angle `M in [-pi, pi]`.
pub fn solve_eccentric_anomaly(mean_anomaly: f64, eccentricity: f64) -> f64 {
    let e = eccentricity.clamp(0.0, 0.9999);
    let m = (mean_anomaly + PI).rem_euclid(TAU) - PI;

    let mut ea = if e > 0.8 { PI * m.signum() } else { m };
    for _ in 0..8 {
        let f = ea - e * ea.sin() - m;
        let df = 1.0 - e * ea.cos();
        let delta = f / df.max(1e-12);
        ea -= delta;
        if delta.abs() < 1e-13 {
            break;
        }
    }
    ea
}

/// Rotates a perifocal vector `(p, q)` (with `+p` toward periapsis, `+q` along prograde
/// orbital motion in the `XZ` plane) into the 3D Bevy Y-up inertial frame.
fn perifocal_to_inertial(p: f64, q: f64, inc: f64, lan: f64, argp: f64) -> DVec3 {
    // 1. Rotate by argument of periapsis `argp` in the orbital plane (around +Y)
    let (s_w, c_w) = argp.sin_cos();
    let x1 = p * c_w - q * s_w;
    let z1 = p * s_w + q * c_w;

    // 2. Tilt by inclination `inc` around the ascending node (+X)
    let (s_i, c_i) = inc.sin_cos();
    let x2 = x1;
    let y2 = z1 * s_i;
    let z2 = z1 * c_i;

    // 3. Rotate by longitude of ascending node `lan` around +Y
    let (s_o, c_o) = lan.sin_cos();
    DVec3::new(x2 * c_o - z2 * s_o, y2, x2 * s_o + z2 * c_o)
}

/// Computes the 3D orbital offset in AU from the host body at `elapsed_years`.
pub fn kepler_offset_au(elements: &KeplerElements, elapsed_years: f64) -> DVec3 {
    let mean_anomaly =
        (elapsed_years / elements.period_years.max(1e-7)) * TAU + elements.phase_offset;
    let e = elements.eccentricity.clamp(0.0, 0.9999);
    let ea = solve_eccentric_anomaly(mean_anomaly, e);

    let a = elements.semi_major_au;
    let b = a * (1.0 - e * e).sqrt();
    let p = a * (ea.cos() - e);
    let q = b * ea.sin();

    perifocal_to_inertial(
        p,
        q,
        elements.inclination_rad,
        elements.lan_rad,
        elements.arg_periapsis_rad,
    )
}

/// Computes the 3D orbital offset in light-years from the host body at `elapsed_years`.
#[inline]
pub fn kepler_offset_ly(elements: &KeplerElements, elapsed_years: f64) -> DVec3 {
    kepler_offset_au(elements, elapsed_years) * AU_IN_LY
}

/// Converts Keplerian elements at `elapsed_years` into a full 3D `(pos_au, vel_au_per_year)` state vector.
/// Note: for consistency with Kepler's third law, `mu_au3_per_yr2` should match `4*pi^2 * a^3 / T^2`.
pub fn kepler_to_state_au(
    elements: &KeplerElements,
    elapsed_years: f64,
    mu_au3_per_yr2: f64,
) -> StateVector {
    let mean_anomaly =
        (elapsed_years / elements.period_years.max(1e-7)) * TAU + elements.phase_offset;
    let e = elements.eccentricity.clamp(0.0, 0.9999);
    let ea = solve_eccentric_anomaly(mean_anomaly, e);
    let (sin_e, cos_e) = ea.sin_cos();

    let a = elements.semi_major_au;
    let sqrt_1_e2 = (1.0 - e * e).sqrt();
    let p = a * (cos_e - e);
    let q = a * sqrt_1_e2 * sin_e;

    let r = a * (1.0 - e * cos_e);
    let v_scale = (mu_au3_per_yr2 * a).sqrt() / r.max(1e-12);
    let vp = -v_scale * sin_e;
    let vq = v_scale * sqrt_1_e2 * cos_e;

    StateVector {
        pos_au: perifocal_to_inertial(
            p,
            q,
            elements.inclination_rad,
            elements.lan_rad,
            elements.arg_periapsis_rad,
        ),
        vel_au_per_year: perifocal_to_inertial(
            vp,
            vq,
            elements.inclination_rad,
            elements.lan_rad,
            elements.arg_periapsis_rad,
        ),
    }
}

/// Converts a 3D `(pos_au, vel_au_per_year)` state vector (Bevy Y-up, prograde `+X -> +Z`)
/// into classical conic orbital elements. Returns `None` for degenerate radial trajectories.
pub fn state_to_kepler(state: &StateVector, mu_au3_per_yr2: f64) -> Option<ConicElements> {
    let r_vec = state.pos_au;
    let v_vec = state.vel_au_per_year;
    let r = r_vec.length();
    let v2 = v_vec.length_squared();
    if r < 1e-12 || mu_au3_per_yr2 <= 0.0 {
        return None;
    }

    // In Bevy Y-up with prograde motion from +X toward +Z, `z x x = +y`, so `v x r` points +Y.
    let h_vec = v_vec.cross(r_vec);
    let h = h_vec.length();
    if h < 1e-12 {
        return None;
    }

    // Specific orbital energy and semi-major axis
    let energy = 0.5 * v2 - mu_au3_per_yr2 / r;
    let semi_major_au = if energy.abs() > 1e-12 {
        -mu_au3_per_yr2 / (2.0 * energy)
    } else {
        f64::INFINITY
    };

    // Eccentricity vector: e = ((v^2 - mu/r) * r_vec - (r_vec . v_vec) * v_vec) / mu
    let e_vec = ((v2 - mu_au3_per_yr2 / r) * r_vec - r_vec.dot(v_vec) * v_vec) / mu_au3_per_yr2;
    let eccentricity = e_vec.length();

    // Inclination relative to +Y orbital north
    let inclination_rad = (h_vec.y / h).clamp(-1.0, 1.0).acos();

    // Ascending node vector in XZ plane: n = h x (+Y) = (-h.z, 0, h.x)
    // Points along (cos lan, 0, sin lan) matching `perifocal_to_inertial`.
    let n_vec = DVec3::new(-h_vec.z, 0.0, h_vec.x);
    let n = n_vec.length();

    let lan_rad = if n > 1e-10 {
        // Matches perifocal_to_inertial: (x, z) rotated by +lan sends (1, 0) -> (cos lan, sin lan)
        n_vec.z.atan2(n_vec.x).rem_euclid(TAU)
    } else {
        0.0
    };

    // Argument of periapsis
    let arg_periapsis_rad = if eccentricity > 1e-10 {
        if n > 1e-10 {
            let cos_w = (n_vec.dot(e_vec) / (n * eccentricity)).clamp(-1.0, 1.0);
            let mut w = cos_w.acos();
            if e_vec.y < 0.0 {
                w = TAU - w;
            }
            w
        } else {
            e_vec.z.atan2(e_vec.x).rem_euclid(TAU)
        }
    } else {
        0.0
    };

    // True anomaly
    let true_anomaly_rad = if eccentricity > 1e-10 {
        let cos_nu = (e_vec.dot(r_vec) / (eccentricity * r)).clamp(-1.0, 1.0);
        let mut nu = cos_nu.acos();
        if r_vec.dot(v_vec) < 0.0 {
            nu = TAU - nu;
        }
        nu
    } else {
        r_vec.z.atan2(r_vec.x).rem_euclid(TAU)
    };

    let period_years = if semi_major_au.is_finite() && semi_major_au > 0.0 && eccentricity < 1.0 {
        Some(TAU * (semi_major_au.powi(3) / mu_au3_per_yr2).sqrt())
    } else {
        None
    };

    Some(ConicElements {
        semi_major_au,
        eccentricity,
        inclination_rad,
        lan_rad,
        arg_periapsis_rad,
        true_anomaly_rad,
        period_years,
    })
}

/// Computes delta-v and transfer duration for a coplanar circular Hohmann transfer.
pub fn hohmann_transfer(r1_au: f64, r2_au: f64, mu_au3_per_yr2: f64) -> HohmannTransfer {
    let a_transfer = 0.5 * (r1_au + r2_au);
    let v_circ_1 = (mu_au3_per_yr2 / r1_au).sqrt();
    let v_circ_2 = (mu_au3_per_yr2 / r2_au).sqrt();
    let v_trans_1 = (mu_au3_per_yr2 * (2.0 / r1_au - 1.0 / a_transfer)).sqrt();
    let v_trans_2 = (mu_au3_per_yr2 * (2.0 / r2_au - 1.0 / a_transfer)).sqrt();

    let dv1 = (v_trans_1 - v_circ_1).abs();
    let dv2 = (v_circ_2 - v_trans_2).abs();
    let transfer_time_years = PI * (a_transfer.powi(3) / mu_au3_per_yr2).sqrt();

    HohmannTransfer {
        dv1_au_per_year: dv1,
        dv2_au_per_year: dv2,
        total_dv_au_per_year: dv1 + dv2,
        transfer_time_years,
    }
}

/// Standard gravity in `km / s^2` for Tsiolkovsky rocket equation (`g0 = 9.80665 m/s^2`).
pub const G0_KM_S2: f64 = 0.009_806_65;

/// Remaining delta-v (`km/s`) from the Tsiolkovsky rocket equation.
pub fn tsiolkovsky_delta_v_km_s(dry_mass_kg: f64, propellant_kg: f64, isp_s: f64) -> f64 {
    if dry_mass_kg <= 0.0 || propellant_kg <= 0.0 || isp_s <= 0.0 {
        return 0.0;
    }
    let ve = isp_s * G0_KM_S2;
    ve * ((dry_mass_kg + propellant_kg) / dry_mass_kg).ln()
}

/// Computes propellant consumed (`kg`) to perform a `dv_km_s` burn via Tsiolkovsky's equation.
/// Returns `None` if available propellant is insufficient.
pub fn propellant_for_burn_kg(
    dry_mass_kg: f64,
    propellant_kg: f64,
    isp_s: f64,
    dv_km_s: f64,
) -> Option<f64> {
    if dv_km_s <= 0.0 {
        return Some(0.0);
    }
    if dry_mass_kg <= 0.0 || isp_s <= 0.0 {
        return None;
    }
    let ve = isp_s * G0_KM_S2;
    let m0 = dry_mass_kg + propellant_kg;
    let mf = m0 * (-dv_km_s / ve).exp();
    if mf < dry_mass_kg - 1e-6 {
        return None;
    }
    Some((m0 - mf).clamp(0.0, propellant_kg))
}

/// Applies an impulsive maneuver `(prograde, normal, radial)` in `km/s` onto a `(r, v)` state vector
/// using the local VNC/RTN frame (`+prograde` along `v`, `+normal` along `v x r`, `+radial` outward).
pub fn apply_maneuver_dv(
    state: &StateVector,
    prograde_km_s: f64,
    normal_km_s: f64,
    radial_km_s: f64,
) -> StateVector {
    let prograde = state.vel_au_per_year.normalize_or_zero();
    let normal = state
        .vel_au_per_year
        .cross(state.pos_au)
        .normalize_or_zero();
    // In Bevy Y-up with prograde +X->+Z and normal +Y, `prograde x normal` points radially outward!
    let radial = prograde.cross(normal).normalize_or_zero();

    let dv_au_yr = (prograde * prograde_km_s + normal * normal_km_s + radial * radial_km_s)
        / AU_PER_YEAR_TO_KM_S;

    StateVector {
        pos_au: state.pos_au,
        vel_au_per_year: state.vel_au_per_year + dv_au_yr,
    }
}

/// Converts a bound elliptical `(pos_au, vel_au_per_year)` state vector directly into
/// epoch-zero `KeplerElements` (so `kepler_offset_au(&elem, 0.0) == state.pos_au`).
/// Returns `None` for hyperbolic/parabolic (`e >= 1`) or degenerate trajectories.
pub fn state_to_kepler_elements(
    state: &StateVector,
    mu_au3_per_yr2: f64,
) -> Option<KeplerElements> {
    let conic = state_to_kepler(state, mu_au3_per_yr2)?;
    let period = conic.period_years?;
    if conic.eccentricity >= 0.995 || conic.semi_major_au <= 0.0 || !conic.semi_major_au.is_finite()
    {
        return None;
    }

    // Convert true anomaly `nu` -> eccentric anomaly `E` -> mean anomaly `M0`
    let e = conic.eccentricity;
    let half_nu = 0.5 * conic.true_anomaly_rad;
    let ea = 2.0 * (((1.0 - e) / (1.0 + e)).sqrt() * half_nu.tan()).atan();
    let m0 = (ea - e * ea.sin()).rem_euclid(TAU);

    Some(KeplerElements {
        semi_major_au: conic.semi_major_au,
        eccentricity: e,
        inclination_rad: conic.inclination_rad,
        lan_rad: conic.lan_rad,
        arg_periapsis_rad: conic.arg_periapsis_rad,
        period_years: period,
        phase_offset: m0,
    })
}

/// Clips a 3D `f64` line segment `[a, b]` to the origin-centered sphere of radius `max_r`
/// before converting to GPU `Vec3`, eliminating close-up `f32` jitter and segment pop-out.
pub fn clip_segment_to_sphere(a: DVec3, b: DVec3, max_r: f64) -> Option<(Vec3, Vec3)> {
    let r2 = max_r * max_r;
    let a2 = a.length_squared();
    let b2 = b.length_squared();
    if a2 <= r2 && b2 <= r2 {
        return Some((a.as_vec3(), b.as_vec3()));
    }

    let d = b - a;
    let aa = d.length_squared();
    if aa < 1e-18 {
        return None;
    }
    let half_b = a.dot(d);
    let c = a2 - r2;
    let disc = half_b * half_b - aa * c;
    if disc < 0.0 {
        return None;
    }

    let sqrt_d = disc.sqrt();
    let t0 = ((-half_b - sqrt_d) / aa).max(0.0);
    let t1 = ((-half_b + sqrt_d) / aa).min(1.0);
    if t0 >= t1 {
        return None;
    }

    Some(((a + d * t0).as_vec3(), (a + d * t1).as_vec3()))
}

/// Helper converting kilometers to light-years (useful for physical radii & close-orbit math).
#[inline]
pub fn km_to_ly(km: f64) -> f64 {
    km * KM_IN_LY
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kepler_equation_converges_across_eccentricities() {
        for &e in &[0.0, 0.017, 0.205, 0.518, 0.591, 0.92] {
            for k in -12..=12 {
                let m_raw = (k as f64) * 0.73;
                let ea = solve_eccentric_anomaly(m_raw, e);
                let m_wrapped = (m_raw + PI).rem_euclid(TAU) - PI;
                let residual = (ea - e * ea.sin() - m_wrapped).abs();
                assert!(
                    residual < 1e-12,
                    "e={e}, M={m_wrapped}: residual={residual}"
                );
            }
        }
    }

    #[test]
    fn periapsis_apoapsis_and_period_closure_are_exact() {
        let alpha_cen_b = KeplerElements::simple(23.4, 0.518, 12.0_f64.to_radians(), 79.91, 0.0);

        let r_peri = kepler_offset_au(&alpha_cen_b, 0.0).length();
        let expected_peri = 23.4 * (1.0 - 0.518);
        assert!((r_peri - expected_peri).abs() < 1e-11);

        let r_apo = kepler_offset_au(&alpha_cen_b, 79.91 * 0.5).length();
        let expected_apo = 23.4 * (1.0 + 0.518);
        assert!((r_apo - expected_apo).abs() < 1e-11);

        let p0 = kepler_offset_au(&alpha_cen_b, 13.7);
        let p1 = kepler_offset_au(&alpha_cen_b, 13.7 + 79.91);
        assert!((p0 - p1).length() < 1e-11);
    }

    #[test]
    fn kepler_state_roundtrip_and_vis_viva_conservation() {
        // Test inclined, rotated eccentric orbit around Sol
        let a = 1.524_f64;
        let period = (a.powi(3)).sqrt(); // exact Kepler's 3rd law around 1 M_sun
        let elem = KeplerElements {
            semi_major_au: a,
            eccentricity: 0.24,
            inclination_rad: 18.5_f64.to_radians(),
            lan_rad: 49.5_f64.to_radians(),
            arg_periapsis_rad: 112.0_f64.to_radians(),
            period_years: period,
            phase_offset: 0.8,
        };

        let s0 = kepler_to_state_au(&elem, 0.35, MU_SUN_AU3_PER_YR2);
        let s1 = kepler_to_state_au(&elem, 1.12, MU_SUN_AU3_PER_YR2);

        // Vis-viva equation: v^2 == mu * (2/r - 1/a)
        for s in [&s0, &s1] {
            let r = s.pos_au.length();
            let v2 = s.vel_au_per_year.length_squared();
            let expected_v2 = MU_SUN_AU3_PER_YR2 * (2.0 / r - 1.0 / a);
            assert!((v2 - expected_v2).abs() < 1e-10);
        }

        // Specific angular momentum vector h = v x r is conserved
        let h0 = s0.vel_au_per_year.cross(s0.pos_au);
        let h1 = s1.vel_au_per_year.cross(s1.pos_au);
        assert!((h0 - h1).length() < 1e-10);

        // State vector -> Kepler elements round-trip
        let recovered = state_to_kepler(&s0, MU_SUN_AU3_PER_YR2).expect("valid elliptical orbit");
        assert!((recovered.semi_major_au - elem.semi_major_au).abs() < 1e-10);
        assert!((recovered.eccentricity - elem.eccentricity).abs() < 1e-10);
        assert!((recovered.inclination_rad - elem.inclination_rad).abs() < 1e-10);
        assert!((recovered.lan_rad - elem.lan_rad).abs() < 1e-10);
        assert!((recovered.arg_periapsis_rad - elem.arg_periapsis_rad).abs() < 1e-10);
        assert!((recovered.period_years.unwrap() - period).abs() < 1e-10);
    }

    #[test]
    fn earth_to_mars_hohmann_transfer_matches_astrodynamics() {
        let tr = hohmann_transfer(1.0, 1.524, MU_SUN_AU3_PER_YR2);
        // Standard Earth-Mars Hohmann transfer: ~259 days (~0.709 yr), total dv ~5.59 km/s
        assert!((tr.transfer_time_years - 0.709).abs() < 0.01);
        assert!((tr.total_dv_km_s() - 5.59).abs() < 0.1);
    }

    #[test]
    fn prograde_maneuver_raises_apoapsis_and_preserves_burn_position() {
        let earth_circ = KeplerElements::simple(1.0, 0.0, 0.0, 1.0, 0.7);
        let s0 = kepler_to_state_au(&earth_circ, 0.25, MU_SUN_AU3_PER_YR2);
        let tr = hohmann_transfer(1.0, 1.524, MU_SUN_AU3_PER_YR2);
        let dv1_km_s = tr.dv1_au_per_year * AU_PER_YEAR_TO_KM_S;

        let s_after = apply_maneuver_dv(&s0, dv1_km_s, 0.0, 0.0);
        let new_orbit =
            state_to_kepler_elements(&s_after, MU_SUN_AU3_PER_YR2).expect("bound transfer orbit");

        // Position at t=0 of new epoch must exactly match burn position
        let p_check = kepler_offset_au(&new_orbit, 0.0);
        assert!((p_check - s0.pos_au).length() < 1e-10);

        // Apoapsis of the transfer orbit must reach Mars (~1.524 AU)
        let apoapsis = new_orbit.semi_major_au * (1.0 + new_orbit.eccentricity);
        assert!((apoapsis - 1.524).abs() < 1e-4);
    }

    #[test]
    fn tsiolkovsky_propellant_consumption_is_consistent() {
        let dry = 1200.0;
        let prop = 4800.0;
        let isp = 850.0;
        let total_dv = tsiolkovsky_delta_v_km_s(dry, prop, isp);
        assert!((total_dv - 13.42).abs() < 0.05);

        let used = propellant_for_burn_kg(dry, prop, isp, 3.0).expect("enough propellant");
        let rem_dv = tsiolkovsky_delta_v_km_s(dry, prop - used, isp);
        assert!(((total_dv - 3.0) - rem_dv).abs() < 1e-9);
        assert!(propellant_for_burn_kg(dry, prop, isp, total_dv + 1.0).is_none());
    }

    #[test]
    fn clip_segment_to_sphere_handles_crossing_and_outside_segments() {
        let clipped = clip_segment_to_sphere(DVec3::new(0.0, 0.0, 0.0), DVec3::new(20.0, 0.0, 0.0), 10.0)
            .expect("crossing segment must clip");
        assert!((clipped.0 - Vec3::ZERO).length() < 1e-5);
        assert!((clipped.1 - Vec3::new(10.0, 0.0, 0.0)).length() < 1e-5);

        assert!(clip_segment_to_sphere(DVec3::new(15.0, 15.0, 0.0), DVec3::new(25.0, 15.0, 0.0), 10.0).is_none());
    }
}
