//! The constellation: stars joined by thin lines, which light up one after the other. The Music view and the closed notch
//! draw the song as a line of stars, and the rings of the other views are stars in a circle (`constellation::draw_ring`).

use crate::*;

/// A star that is still to come.
const DIM_STAR: [u8; 3] = [96, 107, 132];

/// A row of stars from left to right: its left edge, the height its middle is at, its width, and how far the stars
/// reach above and below the middle. In pixels.
#[derive(Clone, Copy)]
pub(crate) struct StarLine {
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) w: f32,
    pub(crate) reach: f32,
    pub(crate) stars: usize,
}

/// A number made from a text, always the same for the same text: every song has a constellation of its own.
pub(crate) fn seed_of(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3))
}

/// A number from 0 to 1 that depends on `seed` and `i` only.
fn chance(seed: u64, i: u64) -> f32 {
    let mut z = seed.wrapping_add(i.wrapping_add(1).wrapping_mul(0x9e37_79b9_7f4a_7c15));
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
}

/// Where the stars are, as (how far along, how high from -1 to 1). They go up and down in turn, each by a different
/// amount, and stand a little out of step.
fn spots(seed: u64, stars: usize) -> Vec<(f32, f32)> {
    let last = stars.max(2) - 1;
    let first_up = if chance(seed, 99) < 0.5 { -1.0 } else { 1.0 };
    (0..=last)
        .map(|i| {
            let step = if i == 0 || i == last { 0.0 } else { (chance(seed, i as u64) - 0.5) * 0.44 };
            let side = if i.is_multiple_of(2) { first_up } else { -first_up };
            ((i as f32 + step) / last as f32, side * (0.2 + 0.8 * chance(seed, 40 + i as u64)))
        })
        .collect()
}

/// A star with four points, `size` pixels from its middle to a point, with light round it.
pub(crate) fn draw_star(pm: &mut Pixmap, x: f32, y: f32, size: f32, c: [u8; 4], glow: f32) {
    if glow > 0.01 {
        gfx::glow(pm, x, y, size * 1.9, constellation::tone(constellation::EMBER, glow), None);
    }
    let inner = size * 0.2;
    let points: Vec<(f32, f32)> = (0..8)
        .map(|i| {
            let (sin, cos) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
            // The four inner corners sit on the diagonals, `inner` across and down.
            let r = if i % 2 == 0 { size } else { inner * std::f32::consts::SQRT_2 };
            (x + r * cos, y + r * sin)
        })
        .collect();
    fill_path(pm, &points, c);
}

/// Draw the stars at `points` and the lines between them, those before `at` (counted in lines, so 2.5 is halfway
/// between the third star and the fourth) lit. `power` is how bright the light is, `dot` the radius of a star.
pub(crate) fn draw_path(pm: &mut Pixmap, points: &[(f32, f32)], at: f32, power: f32, dot: f32, line: f32, alpha: f32, light: [u8; 3]) {
    let lit = 0.5 + 0.5 * power;
    for (i, pair) in points.windows(2).enumerate() {
        let (a, b) = (pair[0], pair[1]);
        let part = (at - i as f32).clamp(0.0, 1.0);
        let mid = (a.0 + (b.0 - a.0) * part, a.1 + (b.1 - a.1) * part);
        if part < 1.0 {
            stroke_line(pm, mid.0, mid.1, b.0, b.1, line * 0.8, constellation::track(alpha));
        }
        if part > 0.0 {
            stroke_line(pm, a.0, a.1, mid.0, mid.1, line * 4.0, constellation::tone(constellation::EMBER, alpha * power * 0.2));
            stroke_line(pm, a.0, a.1, mid.0, mid.1, line, constellation::tone(light, alpha * lit));
        }
    }
    draw_stars(pm, points, at, power, dot, alpha);
}

/// Draw only the stars at `points`, lit as in `draw_path`.
pub(crate) fn draw_stars(pm: &mut Pixmap, points: &[(f32, f32)], at: f32, power: f32, dot: f32, alpha: f32) {
    for (i, &(x, y)) in points.iter().enumerate() {
        // A star comes on as the light reaches it.
        let on = (at - i as f32 + 0.08).clamp(0.0, 0.08) / 0.08;
        if on > 0.0 {
            gfx::glow(pm, x, y, dot * 3.4, constellation::tone(constellation::EMBER, alpha * power * on * 0.5), None);
        }
        let c = gfx::mix(constellation::tone(DIM_STAR, alpha), constellation::tone([255, 255, 255], alpha), on);
        fill_circle(pm, x, y, dot, c);
    }
}

impl StarLine {
    fn points(&self, seed: u64) -> Vec<(f32, f32)> {
        spots(seed, self.stars).into_iter().map(|(along, up)| (self.x + along * self.w, self.y + up * self.reach)).collect()
    }

    /// How many lines of the constellation lie before the part `done` (0 to 1) of its width, and the spot there.
    fn reached(points: &[(f32, f32)], x: f32) -> (f32, (f32, f32)) {
        for (i, pair) in points.windows(2).enumerate() {
            let (a, b) = (pair[0], pair[1]);
            if x <= b.0 {
                let part = ((x - a.0) / (b.0 - a.0).max(1e-3)).clamp(0.0, 1.0);
                return (i as f32 + part, (a.0 + (b.0 - a.0) * part, a.1 + (b.1 - a.1) * part));
            }
        }
        ((points.len() - 1) as f32, points[points.len() - 1])
    }

    /// Draw the line with `done` (0 to 1) of it lit and a big star, `star` pixels, where the light has got to.
    pub(crate) fn draw(&self, pm: &mut Pixmap, seed: u64, done: f32, power: f32, s: f32, star: f32, alpha: f32) {
        let points = self.points(seed);
        let (at, spot) = Self::reached(&points, self.x + done.clamp(0.0, 1.0) * self.w);
        draw_path(pm, &points, at, power, if self.stars > 6 { 2.2 * s } else { 1.5 * s }, 1.2 * s, alpha, constellation::LIGHT);
        if star > 0.0 {
            draw_star(pm, spot.0, spot.1, star, constellation::tone([255, 255, 255], alpha), alpha * power * 0.85);
        }
    }
}

/// Tiny stars behind what is on the open notch: `w` by `h` pixels from (`x`, `y`). `alpha` is how far
/// the notch has opened.
pub(crate) fn draw_dust(pm: &mut Pixmap, (x, y, w, h): (f32, f32, f32, f32), s: f32, alpha: f32) {
    const FIELD: (f32, f32) = (760.0, 520.0);
    let edge = 10.0 * s;
    // While the notch opens they spread from its middle and come on one after the other.
    let spread = 0.62 + 0.38 * alpha;
    for i in 0..420 {
        let at = |k: u64| chance(0x5ca1_ab1e, i * 4 + k);
        // From the middle outwards, so that they do not move while the notch widens.
        let (px, py) = (x + w / 2.0 + (at(0) - 0.5) * FIELD.0 * s * spread, y + at(1) * FIELD.1 * s * spread);
        if px < x + edge || px > x + w - edge || py > y + h - edge {
            continue;
        }
        fill_circle(pm, px, py, (0.35 + 0.5 * at(2)) * s, constellation::tone([200, 215, 255], (alpha * 1.8 - 0.8 * at(3)).clamp(0.0, 1.0) * (0.08 + 0.2 * at(3))));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINE: StarLine = StarLine { x: 20.0, y: 40.0, w: 200.0, reach: 12.0, stars: 10 };

    #[test]
    fn every_song_has_its_own_stars_and_keeps_them() {
        let (a, b) = (LINE.points(seed_of("Blue Hour|Sky Island")), LINE.points(seed_of("Another song|Somebody")));
        assert_eq!(a, LINE.points(seed_of("Blue Hour|Sky Island")));
        assert_ne!(a, b);
    }

    #[test]
    fn the_stars_go_from_end_to_end_and_stay_in_their_room() {
        for seed in 0..500 {
            let points = LINE.points(seed);
            assert_eq!(points.len(), 10);
            assert!((points[0].0 - 20.0).abs() < 0.01 && (points[9].0 - 220.0).abs() < 0.01);
            assert!(points.windows(2).all(|p| p[1].0 - p[0].0 > 5.0), "in order, with room between them");
            assert!(points.iter().all(|p| (p.1 - 40.0).abs() <= 12.0));
        }
    }

    #[test]
    fn the_light_gets_as_far_along_as_the_song() {
        for seed in 0..50 {
            let points = LINE.points(seed);
            for step in 0..=100 {
                let x = 20.0 + 2.0 * step as f32;
                let (at, spot) = StarLine::reached(&points, x);
                assert!((spot.0 - x).abs() < 0.01 && (0.0..=9.0).contains(&at));
            }
        }
    }

    #[test]
    fn dust_stays_inside_the_notch() {
        let mut pm = Pixmap::new(300, 200).unwrap();
        draw_dust(&mut pm, (30.0, 0.0, 240.0, 150.0), 1.0, 1.0);
        let seen = |x: u32, y: u32| pm.pixel(x, y).unwrap().alpha() > 0;
        assert!((0..200).any(|y| (30..270).any(|x| seen(x, y))));
        assert!((0..200).all(|y| (0..300).all(|x| !seen(x, y) || ((38..262).contains(&x) && y < 142))));
    }
}
