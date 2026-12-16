//! Wind field + particle advection. This is what makes the map feel like Windy.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct WindField {
    pub nx: usize,
    pub ny: usize,
    pub lat_step: f64,
    pub lon_step: f64,
    pub center_lat: f64,
    pub center_lon: f64,
    /// Eastward component, km/h.
    pub u: Vec<f64>,
    /// Northward component, km/h.
    pub v: Vec<f64>,
    pub valid: Vec<bool>,
}

impl WindField {
    /// Bilinear sample; `x` grows east, `y` grows south, both in `0..=1`.
    pub fn sample(&self, x: f64, y: f64) -> (f64, f64) {
        if self.nx < 2 || self.ny < 2 || self.u.len() < self.nx * self.ny {
            return (0.0, 0.0);
        }
        let fx = x.clamp(0.0, 1.0) * (self.nx - 1) as f64;
        let fy = y.clamp(0.0, 1.0) * (self.ny - 1) as f64;
        let x0 = (fx.floor() as usize).min(self.nx - 2);
        let y0 = (fy.floor() as usize).min(self.ny - 2);
        let tx = fx - x0 as f64;
        let ty = fy - y0 as f64;

        let idx = |i: usize, j: usize| j * self.nx + i;
        let mix = |get: &dyn Fn(usize) -> f64| {
            let a = get(idx(x0, y0)) * (1.0 - tx) + get(idx(x0 + 1, y0)) * tx;
            let b = get(idx(x0, y0 + 1)) * (1.0 - tx) + get(idx(x0 + 1, y0 + 1)) * tx;
            a * (1.0 - ty) + b * ty
        };
        let u = mix(&|i| self.u[i]);
        let v = mix(&|i| self.v[i]);
        (u, v)
    }

    pub fn max_speed(&self) -> f64 {
        self.u
            .iter()
            .zip(self.v.iter())
            .map(|(u, v)| (u * u + v * v).sqrt())
            .fold(0.1, f64::max)
    }

    pub fn mean_speed(&self) -> f64 {
        let n = self.u.len().max(1) as f64;
        let total: f64 = self
            .u
            .iter()
            .zip(self.v.iter())
            .map(|(u, v)| (u * u + v * v).sqrt())
            .sum();
        total / n
    }

    /// Geographic bounds, for the legend under the map.
    pub fn bounds(&self) -> (f64, f64, f64, f64) {
        let half_lat = (self.ny as f64 - 1.0) / 2.0 * self.lat_step;
        let half_lon = (self.nx as f64 - 1.0) / 2.0 * self.lon_step;
        (
            self.center_lat - half_lat,
            self.center_lat + half_lat,
            self.center_lon - half_lon,
            self.center_lon + half_lon,
        )
    }
}

#[derive(Clone, Debug, Default)]
pub struct Particle {
    pub x: f64,
    pub y: f64,
    pub prev: Option<(f64, f64)>,
    pub age: u16,
    pub life: u16,
    pub speed: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Particles {
    pub items: Vec<Particle>,
    seed: u64,
}

impl Particles {
    pub fn new(count: usize) -> Self {
        let mut p = Self {
            items: Vec::with_capacity(count),
            seed: 0x9E37_79B9_7F4A_7C15,
        };
        for i in 0..count {
            let x = p.rand();
            let y = p.rand();
            let life = 60 + (p.rand() * 140.0) as u16;
            p.items.push(Particle {
                x,
                y,
                prev: None,
                age: (i as u16) % life,
                life,
                speed: 0.0,
            });
        }
        p
    }

    fn rand(&mut self) -> f64 {
        // xorshift64* — deterministic and dependency-free.
        let mut x = self.seed;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.seed = x;
        ((x.wrapping_mul(0x2545_F491_4F6C_DD1D)) >> 11) as f64 / (1u64 << 53) as f64
    }

    pub fn respawn(&mut self, i: usize) {
        let x = self.rand();
        let y = self.rand();
        let life = 60 + (self.rand() * 140.0) as u16;
        if let Some(p) = self.items.get_mut(i) {
            *p = Particle {
                x,
                y,
                prev: None,
                age: 0,
                life,
                speed: 0.0,
            };
        }
    }

    /// Midpoint (RK2) advection, one visual step.
    pub fn advance(&mut self, field: &WindField, scale: f64) {
        let max = field.max_speed();
        for i in 0..self.items.len() {
            let (x, y) = (self.items[i].x, self.items[i].y);
            let (u0, v0) = field.sample(x, y);
            let mx = x + u0 / max * scale * 0.5;
            let my = y - v0 / max * scale * 0.5;
            let (u1, v1) = field.sample(mx, my);
            let nx = x + u1 / max * scale;
            let ny = y - v1 / max * scale;
            let speed = (u1 * u1 + v1 * v1).sqrt();
            let age = self.items[i].age.saturating_add(1);
            let life = self.items[i].life;

            if nx < 0.0 || nx > 1.0 || ny < 0.0 || ny > 1.0 || age >= life {
                let rx = self.rand();
                let ry = self.rand();
                let nlife = 60 + (self.rand() * 140.0) as u16;
                self.items[i] = Particle {
                    x: rx,
                    y: ry,
                    prev: None,
                    age: 0,
                    life: nlife,
                    speed: 0.0,
                };
            } else {
                let p = &mut self.items[i];
                p.prev = Some((x, y));
                p.speed = speed;
                p.age = age;
                p.x = nx;
                p.y = ny;
            }
        }
    }

    pub fn resize(&mut self, count: usize) {
        if self.items.len() < count {
            while self.items.len() < count {
                let i = self.items.len();
                self.items.push(Particle {
                    x: 0.5,
                    y: 0.5,
                    prev: None,
                    age: 0,
                    life: 100,
                    speed: 0.0,
                });
                self.respawn(i);
            }
        } else {
            self.items.truncate(count);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn uniform(speed: f64, dir: f64) -> WindField {
        let (nx, ny) = (4, 3);
        let rad = dir.to_radians();
        WindField {
            nx,
            ny,
            lat_step: 0.1,
            lon_step: 0.1,
            center_lat: 0.0,
            center_lon: 0.0,
            u: vec![-speed * rad.sin(); nx * ny],
            v: vec![-speed * rad.cos(); nx * ny],
            valid: vec![true; nx * ny],
        }
    }

    #[test]
    fn bilinear_is_exact_on_uniform_fields() {
        let f = uniform(10.0, 0.0);
        let (u, v) = f.sample(0.37, 0.61);
        assert!(u.abs() < 1e-9);
        // Wind from the north blows south: the northward component is negative.
        assert!((v + 10.0).abs() < 1e-9, "v={v}");
        let (u2, v2) = f.sample(0.5, 0.5);
        assert!(u2.abs() < 1e-9);
        assert!((v2 + 10.0).abs() < 1e-9);
    }

    #[test]
    fn corners_clamp() {
        let f = uniform(5.0, 90.0);
        for (x, y) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0), (-1.0, 2.0)] {
            let (u, _) = f.sample(x, y);
            assert!((u - (-5.0)).abs() < 1e-9, "u={u} at {x},{y}");
        }
    }

    #[test]
    fn particles_stay_in_bounds() {
        let f = uniform(60.0, 135.0);
        let mut p = Particles::new(200);
        for _ in 0..500 {
            p.advance(&f, 0.02);
            for item in &p.items {
                assert!((0.0..=1.0).contains(&item.x), "x out of bounds: {}", item.x);
                assert!((0.0..=1.0).contains(&item.y), "y out of bounds: {}", item.y);
            }
        }
    }

    #[test]
    fn resize_is_idempotent() {
        let mut p = Particles::new(10);
        p.resize(50);
        assert_eq!(p.items.len(), 50);
        p.resize(5);
        assert_eq!(p.items.len(), 5);
        p.resize(5);
        assert_eq!(p.items.len(), 5);
    }
}
