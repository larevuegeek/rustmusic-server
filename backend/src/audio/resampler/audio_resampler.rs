//! Rééchantillonnage polyphase par sinus cardinal fenêtré (Kaiser).
//!
//! Le rapport des fréquences est réduit en fraction L/M (44 100 → 48 000 : 160/147). Chaque
//! échantillon de sortie k se situe à la position k·M/L de l'entrée : partie entière `i`,
//! phase `p = k·M mod L`. Une table de L phases de `taps` coefficients évite tout calcul de
//! sinus pendant le traitement. En descente de fréquence, la coupure suit la nouvelle
//! fréquence de Nyquist et le filtre s'allonge d'autant. Gain unitaire, retard nul :
//! la sortie k correspond exactement à l'instant k / f_sortie.

/// Coefficients par phase en montée de fréquence ; multipliés par M/L en descente.
const BASE_TAPS: usize = 64;
/// Au-delà, les phases sont interpolées dans une table de cette taille.
const MAX_PHASES: usize = 2048;
/// Bande passante conservée, en fraction de la fréquence de Nyquist la plus basse.
const PASSBAND: f64 = 0.94;
/// Kaiser β ≈ 9 : affaiblissement d'environ 90 dB hors bande.
const KAISER_BETA: f64 = 9.0;

fn gcd(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

/// Fonction de Bessel modifiée I0 (série), pour la fenêtre de Kaiser.
fn bessel_i0(x: f64) -> f64 {
    let mut sum = 1.0;
    let mut term = 1.0;
    let half = x / 2.0;
    for k in 1..64 {
        term *= half / k as f64;
        let squared = term * term;
        sum += squared;
        if squared < sum * 1e-17 {
            break;
        }
    }
    sum
}

pub struct AudioResampler {
    up: u64,
    down: u64,
    taps: usize,
    phases: usize,
    /// `phases + 1` lignes de `taps` coefficients (la dernière sert à l'interpolation).
    filter: Vec<f32>,
    /// Historique par canal : `taps - 1` échantillons de contexte puis l'entrée en attente.
    history: Vec<Vec<f32>>,
    /// Numérateur de la position du prochain échantillon de sortie dans l'historique,
    /// en unités de 1/L d'échantillon d'entrée.
    position: u64,
    input_rate: u32,
    output_rate: u32,
}

impl AudioResampler {
    pub fn new(input_rate: u32, output_rate: u32, channels: usize) -> Self {
        let divisor = gcd(u64::from(input_rate), u64::from(output_rate));
        let up = u64::from(output_rate) / divisor;
        let down = u64::from(input_rate) / divisor;
        let ratio = up as f64 / down as f64;
        let cutoff = ratio.min(1.0) * PASSBAND;
        let taps = ((BASE_TAPS as f64 / ratio.min(1.0)).ceil() as usize).next_multiple_of(2);
        let phases = (up as usize).min(MAX_PHASES);
        let half = taps as f64 / 2.0;

        let mut filter = vec![0f32; (phases + 1) * taps];
        for phase in 0..=phases {
            let fraction = phase as f64 / phases as f64;
            let row = &mut filter[phase * taps..(phase + 1) * taps];
            let mut values = vec![0f64; taps];
            for (tap, value) in values.iter_mut().enumerate() {
                // Distance (en échantillons d'entrée) entre l'échantillon lu et l'instant visé.
                let distance = tap as f64 - (half - 1.0) - fraction;
                let x = std::f64::consts::PI * cutoff * distance;
                let sinc = if x.abs() < 1e-12 { 1.0 } else { x.sin() / x };
                let relative = distance / half;
                let window = if relative.abs() >= 1.0 {
                    0.0
                } else {
                    bessel_i0(KAISER_BETA * (1.0 - relative * relative).sqrt()) / bessel_i0(KAISER_BETA)
                };
                *value = sinc * window;
            }
            // Gain continu unitaire pour chaque phase.
            let sum: f64 = values.iter().sum();
            for (target, value) in row.iter_mut().zip(values) {
                *target = (value / sum) as f32;
            }
        }

        Self {
            up,
            down,
            taps,
            phases,
            filter,
            history: vec![vec![0.0; taps / 2 - 1]; channels],
            position: 0,
            input_rate,
            output_rate,
        }
    }

    pub fn input_rate(&self) -> u32 {
        self.input_rate
    }

    pub fn output_rate(&self) -> u32 {
        self.output_rate
    }

    /// Retard de l'entrée nécessaire avant de pouvoir produire : la moitié du filtre.
    fn lookahead(&self) -> usize {
        self.taps / 2
    }

    /// Ajoute des échantillons planaires et ajoute à `output` tout ce qui peut être produit.
    pub fn process(&mut self, input: &[&[f32]], output: &mut [Vec<f32>]) {
        for (history, plane) in self.history.iter_mut().zip(input) {
            history.extend_from_slice(plane);
        }
        self.produce(output);
    }

    /// Termine le flux : complète par des zéros pour rendre la fin du signal.
    pub fn flush(&mut self, output: &mut [Vec<f32>]) {
        let padding = vec![0.0f32; self.lookahead()];
        for history in &mut self.history {
            history.extend_from_slice(&padding);
        }
        self.produce(output);
    }

    fn produce(&mut self, output: &mut [Vec<f32>]) {
        let available = self.history.first().map_or(0, |history| history.len());
        let taps = self.taps;
        loop {
            let index = (self.position / self.up) as usize;
            if index + taps > available {
                break;
            }
            let remainder = self.position % self.up;
            if self.phases as u64 == self.up {
                // Table exacte : une seule ligne de coefficients.
                let row = &self.filter[remainder as usize * taps..(remainder as usize + 1) * taps];
                for (history, target) in self.history.iter().zip(output.iter_mut()) {
                    target.push(dot(row, &history[index..index + taps]));
                }
            } else {
                // L très grand : interpolation linéaire entre deux lignes voisines.
                let scaled = remainder as f64 * self.phases as f64 / self.up as f64;
                let phase = scaled.floor() as usize;
                let weight = (scaled - phase as f64) as f32;
                let first = &self.filter[phase * taps..(phase + 1) * taps];
                let second = &self.filter[(phase + 1) * taps..(phase + 2) * taps];
                for (history, target) in self.history.iter().zip(output.iter_mut()) {
                    let window = &history[index..index + taps];
                    let a = dot(first, window);
                    let b = dot(second, window);
                    target.push(a + (b - a) * weight);
                }
            }
            self.position += self.down;
        }
        // Oublier l'entrée qui ne servira plus, en gardant la position cohérente.
        let consumed = ((self.position / self.up) as usize).min(available);
        if consumed > 0 {
            for history in &mut self.history {
                history.drain(..consumed);
            }
            self.position -= consumed as u64 * self.up;
        }
    }
}

/// Produit scalaire sur 8 accumulateurs indépendants : le compilateur peut vectoriser, et
/// chaque addition n'attend plus la précédente (une somme flottante unique est séquentielle).
#[inline(always)]
fn dot(coefficients: &[f32], samples: &[f32]) -> f32 {
    let mut lanes = [0f32; 8];
    let mut coefficient_chunks = coefficients.chunks_exact(8);
    let mut sample_chunks = samples.chunks_exact(8);
    for (c, s) in (&mut coefficient_chunks).zip(&mut sample_chunks) {
        for lane in 0..8 {
            lanes[lane] += c[lane] * s[lane];
        }
    }
    let mut sum = lanes.iter().sum::<f32>();
    for (c, s) in coefficient_chunks.remainder().iter().zip(sample_chunks.remainder()) {
        sum += c * s;
    }
    sum
}

#[cfg(test)]
#[path = "audio_resampler_tests.rs"]
mod tests;
