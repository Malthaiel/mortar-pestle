//! cava's bars (`karlstav/cava` `cavacore.c`, MIT; his pick 2026-11-09 for the movement)
//! with Caelestia's numbers (`plugin/src/Caelestia/Services/cavaprovider.cpp` at
//! 0e6da61: `cava_init(60 bars, rate, 1 channel, autosens, 0.85 noise reduction, 50 Hz,
//! 10 kHz)`, then its monstercat filter at 1.5), for the bars round the cookie cover
//! (his ask 2026-11-21). Ported 2026-11-09 for the music box's first bars (scrapped that
//! night, kept in the Citadel `.trash/music-box-bars-2026-11-09/`): the sound mixed to
//! one channel, a frame each 60th of a second on the sound being heard (`mp_tap`).

use std::f64::consts::PI;

/// Caelestia's `visualiserBars`.
pub const BARS: usize = 60;
/// Frames a second.
pub const RATE: f64 = 60.0;
const LOW: f64 = 50.0;
const HIGH: f64 = 10000.0;
/// Under this the bars read the transform twice as long (cava's bass).
const BASS: f64 = 100.0;
const NOISE: f64 = 0.85;
/// cava's input scale: its samples are 16-bit.
const INPUT: f64 = 32768.0;
/// Caelestia's monstercat filter: each bar at least its neighbour's over this.
const MONSTERCAT: f64 = 1.5;

/// A transform of `n` samples with cava's Hann window.
struct Fft {
    window: Vec<f64>,
    turn: Vec<(f64, f64)>,
    re: Vec<f64>,
    im: Vec<f64>,
}

impl Fft {
    fn new(n: usize) -> Fft {
        Fft {
            window: (0..n).map(|i| 0.5 * (1.0 - (2.0 * PI * i as f64 / (n - 1) as f64).cos())).collect(),
            turn: (0..n / 2).map(|k| (-2.0 * PI * k as f64 / n as f64).sin_cos()).map(|(s, c)| (c, s)).collect(),
            re: vec![0.0; n],
            im: vec![0.0; n],
        }
    }

    /// Transforms the newest `n` of `samples`; then `magnitude(i)`.
    fn run(&mut self, samples: &[f64]) {
        let n = self.re.len();
        for (i, s) in samples[samples.len() - n..].iter().enumerate() {
            (self.re[i], self.im[i]) = (s * INPUT * self.window[i], 0.0);
        }
        let mut j = 0;
        for i in 1..n {
            let mut bit = n >> 1;
            while j & bit != 0 {
                j ^= bit;
                bit >>= 1;
            }
            j ^= bit;
            if i < j {
                self.re.swap(i, j);
                self.im.swap(i, j);
            }
        }
        let mut size = 2;
        while size <= n {
            let (half, step) = (size / 2, n / size);
            for start in (0..n).step_by(size) {
                for k in 0..half {
                    let (wr, wi) = self.turn[k * step];
                    let (a, b) = (start + k, start + k + half);
                    let (tr, ti) = (wr * self.re[b] - wi * self.im[b], wr * self.im[b] + wi * self.re[b]);
                    (self.re[b], self.im[b]) = (self.re[a] - tr, self.im[a] - ti);
                    self.re[a] += tr;
                    self.im[a] += ti;
                }
            }
            size <<= 1;
        }
    }

    fn magnitude(&self, i: usize) -> f64 {
        self.re[i].hypot(self.im[i])
    }
}

/// cava (`cava_init`, `cava_execute`) for one channel, `N` bars: the cookie's 60 on the sound
/// mixed to one (Caelestia's), the bar ripple's 32 on each side (`crate::ripple`, hakuspace's).
pub struct Cava<const N: usize = BARS> {
    pub rate: u32,
    bass: Fft,
    treble: Fft,
    /// Each bar's bins, and how many bars (from the first) read the bass transform.
    bins: Vec<(usize, usize)>,
    bass_bars: usize,
    eq: Vec<f64>,
    sens: f64,
    sens_init: bool,
    noise: f64,
    peak: [f64; N],
    fall: [f64; N],
    prev: [f64; N],
    mem: [f64; N],
    /// The bass transform's length of samples heard last, oldest first.
    pub samples: Vec<f64>,
}

impl<const N: usize> Cava<N> {
    pub fn new(rate: u32) -> Self {
        // `fft_buffer_size`: 512 doubled by the rate's band; the bass's twice that.
        let size = 512
            * match rate {
                0..=8125 => 1,
                8126..=16250 => 2,
                16251..=32500 => 4,
                32501..=75000 => 8,
                75001..=150000 => 16,
                _ => 32,
            };
        let (bass_n, n) = (size * 2, size);
        let half = rate as f64 / 2.0;
        let k = (LOW / HIGH).log10() / (1.0 / (N as f64 + 1.0) - 1.0);
        let min_band = rate as f64 / bass_n as f64;
        let mut cut = vec![0.0; N + 1];
        let mut lower = vec![0usize; N + 1];
        let mut bass_bars = 0;
        for i in 0..=N {
            cut[i] = HIGH * 10f64.powf(-k + (i as f64 + 1.0) / (N as f64 + 1.0) * k);
            if i > 0 && cut[i - 1] >= cut[i] {
                cut[i] = cut[i - 1] + min_band;
            }
            let rel = cut[i] / half;
            let in_bass = cut[i] < BASS;
            lower[i] = if in_bass { (rel * (bass_n / 2) as f64) as usize } else { (rel * (n / 2) as f64).ceil() as usize };
            lower[i] = lower[i].min(if in_bass { bass_n / 2 } else { n / 2 });
            if in_bass {
                bass_bars += 1;
            }
            // A bar at least a bin past the last in the same transform.
            let same = i > 0 && (i < bass_bars) == (i - 1 < bass_bars);
            if same && lower[i] <= lower[i - 1] {
                lower[i] = lower[i - 1] + 1;
            }
        }
        let mut bins = Vec::with_capacity(N);
        let mut eq = Vec::with_capacity(N);
        for i in 0..N {
            let upper = if i + 1 == bass_bars { (cut[i + 1] / half * (bass_n / 2) as f64) as usize } else { lower[i + 1] }.saturating_sub(1).max(lower[i]);
            bins.push((lower[i], upper));
            let len = if i < bass_bars { bass_n } else { n };
            eq.push(cut[i + 1].powf(0.85) / 2f64.powi(28) / (len as f64).log2() / (upper - lower[i] + 1) as f64);
        }
        Cava { rate, bass: Fft::new(bass_n), treble: Fft::new(n), bins, bass_bars, eq, sens: 1.0, sens_init: true, noise: NOISE, peak: [0.0; N], fall: [0.0; N], prev: [0.0; N], mem: [0.0; N], samples: vec![0.0; bass_n] }
    }

    /// cava's `noise_reduction` (0 to 1) in place of Caelestia's 0.85.
    pub fn noise(mut self, noise: f64) -> Self {
        self.noise = noise;
        self
    }

    /// One frame over `samples`: the bars, 0 to 1.
    pub fn frame(&mut self) -> [f64; N] {
        let silence = self.samples.iter().all(|&s| s == 0.0);
        self.bass.run(&self.samples);
        self.treble.run(&self.samples);
        let mut out = [0.0; N];
        for (i, o) in out.iter_mut().enumerate() {
            let (lo, hi) = self.bins[i];
            let fft = if i < self.bass_bars { &self.bass } else { &self.treble };
            *o = (lo..=hi).map(|b| fft.magnitude(b)).sum::<f64>() * self.eq[i] * self.sens;
        }
        let rate_mod = 66.0 / RATE;
        let gravity = rate_mod.powf(2.5) * 2.0 / self.noise;
        let integral = rate_mod.powf(0.1);
        let mut overshoot = false;
        for (i, o) in out.iter_mut().enumerate() {
            if *o < self.prev[i] {
                *o = (self.peak[i] * (1.0 - self.fall[i] * self.fall[i] * gravity)).max(0.0);
                self.fall[i] += 0.028;
            } else {
                (self.peak[i], self.fall[i]) = (*o, 0.0);
            }
            self.prev[i] = *o;
            *o += self.mem[i] * self.noise / integral;
            self.mem[i] = *o;
            if *o > 1.0 {
                overshoot = true;
                *o = 1.0;
            }
        }
        if overshoot {
            self.sens *= 1.0 - 0.02 * rate_mod;
            self.sens_init = false;
        } else if !silence {
            self.sens *= 1.0 + 0.001 * rate_mod;
            if self.sens_init {
                self.sens *= 1.0 + 0.1 * rate_mod;
            }
        }
        out
    }
}

/// Caelestia's monstercat pass: each bar raised to its neighbours' fall-off (left to right,
/// then right to left), so a peak spreads into a slope.
pub fn monstercat(bars: &mut [f64; BARS]) {
    let mut carry = 0.0f64;
    let mut left = [0.0; BARS];
    for (l, &v) in left.iter_mut().zip(bars.iter()) {
        carry = v.max(carry / MONSTERCAT);
        *l = carry;
    }
    carry = 0.0;
    for (b, l) in bars.iter_mut().zip(left).rev() {
        carry = b.max(carry / MONSTERCAT);
        *b = l.max(carry);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tone_lifts_its_bar() {
        let mut c = Cava::<BARS>::new(48000);
        let n = c.samples.len();
        for (i, s) in c.samples.iter_mut().enumerate() {
            *s = 0.3 * (2.0 * PI * 1000.0 * i as f64 / 48000.0).sin();
        }
        let mut out = [0.0; BARS];
        for _ in 0..120 {
            out = c.frame();
        }
        let top = (0..BARS).max_by(|&x, &y| out[x].total_cmp(&out[y])).unwrap();
        let (lo, hi) = c.bins[top];
        let bin = 1000.0 / (48000.0 / if top < c.bass_bars { n } else { n / 2 } as f64);
        assert!((lo as f64 - 1.0..=hi as f64 + 1.0).contains(&bin), "bar {top} bins {lo}..{hi}, tone at {bin}");
        assert!(out[top] > 0.5, "{out:?}");
    }

    #[test]
    fn bars_cover_the_range_in_order() {
        let c = Cava::<BARS>::new(48000);
        assert!(c.bass_bars > 0 && c.bass_bars < BARS);
        for w in c.bins[c.bass_bars..].windows(2) {
            assert!(w[0].1 < w[1].0 && w[0].0 <= w[0].1, "{:?}", c.bins);
        }
    }

    #[test]
    fn monstercat_spreads_a_peak() {
        let mut b = [0.0; BARS];
        b[10] = 0.9;
        monstercat(&mut b);
        assert!((b[9] - 0.6).abs() < 1e-9 && (b[11] - 0.6).abs() < 1e-9 && b[10] == 0.9, "{:?}", &b[8..13]);
    }
}
