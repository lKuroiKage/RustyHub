//! Icons: draws SVGs and images and applies the 3D filter, the same for all.
use resvg::{tiny_skia::*, usvg::{Options, Tree}};

const N: usize = 384; // side of the result
const Z: u32 = 512;

/// An SVG in a square of `lato` pixels. RGBA with premultiplied alpha.
pub fn svg(dati: &[u8], lato: u32) -> Vec<u8> { disegna(dati, lato).map(Pixmap::take).unwrap_or(vec![0; (lato * lato * 4) as usize]) }

fn disegna(dati: &[u8], lato: u32) -> Option<Pixmap> {
    let t = Tree::from_data(dati, &Options::default()).ok()?;
    let k = lato as f32 / t.size().width().max(t.size().height());
    let mut p = Pixmap::new(lato, lato)?;
    resvg::render(&t, Transform::from_translate((lato as f32 - t.size().width() * k) / 2., (lato as f32 - t.size().height() * k) / 2.).pre_scale(k, k), &mut p.as_mut());
    Some(p)
}
fn immagine(dati: &[u8]) -> Option<Pixmap> {
    let i = image::load_from_memory(dati).ok()?.into_rgba8();
    let mut p = Pixmap::new(i.width(), i.height())?;
    for (d, s) in p.pixels_mut().iter_mut().zip(i.pixels()) { *d = ColorU8::from_rgba(s[0], s[1], s[2], s[3]).premultiply(); }
    let k = Z as f32 / i.width().max(i.height()) as f32;
    let mut o = Pixmap::new(Z, Z)?;
    let t = Transform::from_row(k, 0., 0., k, (Z as f32 - i.width() as f32 * k) / 2., (Z as f32 - i.height() as f32 * k) / 2.);
    o.draw_pixmap(0, 0, p.as_ref(), &morbido(), t, None);
    Some(o)
}
/// Whether there is something to draw in it.
pub fn valida(dati: &[u8]) -> bool { disegna(dati, Z).or_else(|| immagine(dati)).is_some_and(|z| posa(&z, LATO).is_some()) }
fn morbido() -> PixmapPaint { PixmapPaint { quality: FilterQuality::Bicubic, ..Default::default() } }

/// Gaussian blur on one channel.
fn sfoca(c: &[f32], sigma: f32) -> Vec<f32> {
    let m = (sigma * 3.).ceil() as isize;
    let mut k: Vec<f32> = (-m..=m).map(|i| (-(i * i) as f32 / (2. * sigma * sigma)).exp()).collect();
    let s: f32 = k.iter().sum();
    k.iter_mut().for_each(|x| *x /= s);
    let passa = |c: &[f32], dx: isize, dy: isize| -> Vec<f32> {
        (0..N * N).map(|i| { let (x, y) = ((i % N) as isize, (i / N) as isize); k.iter().zip(-m..).map(|(p, d)| {
            let (a, b) = (x + d * dx, y + d * dy);
            if (0..N as isize).contains(&a) && (0..N as isize).contains(&b) { p * c[b as usize * N + a as usize] } else { 0. }
        }).sum() }).collect()
    };
    passa(&passa(c, 1, 0), 0, 1)
}

/// Puts the drawing in the centre, without its margins, with the longest side at `lato` pixels.
fn posa(z: &Pixmap, lato: f32) -> Option<Pixmap> {
    let (mut x0, mut x1, mut y0, mut y1) = (Z, 0, Z, 0);
    for (i, p) in z.pixels().iter().enumerate() { if p.alpha() > 24 { let (x, y) = (i as u32 % Z, i as u32 / Z); x0 = x0.min(x); x1 = x1.max(x); y0 = y0.min(y); y1 = y1.max(y); } }
    if x1 <= x0 || y1 <= y0 { return None }
    let (n, w, h) = (N as f32, (x1 - x0 + 1) as f32, (y1 - y0 + 1) as f32);
    let k = lato / w.max(h);
    let mut f = Pixmap::new(N as u32, N as u32)?;
    f.draw_pixmap(0, 0, z.as_ref(), &morbido(), Transform::from_row(k, 0., 0., k, (n - w * k) / 2. - x0 as f32 * k, (n - h * k) / 2. - y0 as f32 * k), None);
    Some(f)
}
/// Colours and alpha, from 0 to 1.
fn leggi(f: &Pixmap) -> (Vec<Tinta>, Vec<f32>) {
    f.pixels().iter().map(|p| { let c = p.demultiply(); ([c.red(), c.green(), c.blue()].map(|v| v as f32 / 255.), p.alpha() as f32 / 255.) }).unzip()
}
type Tinta = [f32; 3];
fn liscia(a: f32, b: f32, x: f32) -> f32 { let t = ((x - a) / (b - a)).clamp(0., 1.); t * t * (3. - 2. * t) }
fn misto(a: Tinta, b: Tinta, t: f32) -> Tinta { [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t) }
fn luma(c: Tinta) -> f32 { c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11 }
fn caso(x: i32, y: i32, seme: u32) -> f32 {
    let h = (x as u32).wrapping_mul(374761393) ^ (y as u32).wrapping_mul(668265263) ^ seme.wrapping_mul(1442695041);
    let h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    (h ^ (h >> 16)) as f32 / u32::MAX as f32
}
/// Random spots, always the same for the same seed, roughly from 0 to 1.
fn nube(x: f32, y: f32, seme: u32) -> f32 {
    let (mut t, mut peso, mut f) = (0., 0.5, 1.);
    for o in 0..6 {
        let (a, b) = (x * f, y * f);
        let (i, j) = (a.floor(), b.floor());
        let (u, v) = (liscia(0., 1., a - i), liscia(0., 1., b - j));
        let c = |dx, dy| caso(i as i32 + dx, j as i32 + dy, seme + o);
        t += peso * ((c(0, 0) * (1. - u) + c(1, 0) * u) * (1. - v) + (c(0, 1) * (1. - u) + c(1, 1) * u) * v);
        peso *= 0.5;
        f *= 2.03;
    }
    t
}
/// A square with soft corners in the centre.
fn quadrato(lato: f32, r: f32) -> Vec<f32> {
    (0..N * N).map(|i| {
        let [x, y] = [i % N, i / N].map(|v| (v as f32 + 0.5 - N as f32 / 2.).abs() - lato / 2. + r);
        (0.5 + r - (x.max(0.).powf(2.4) + y.max(0.).powf(2.4)).powf(1. / 2.4) - x.max(y).min(0.)).clamp(0., 1.)
    }).collect()
}

fn colore_comune<'a>(c: impl Iterator<Item = &'a Tinta>) -> Tinta {
    let mut conta = std::collections::HashMap::<[u8; 3], (f32, Tinta)>::new();
    for c in c { let e = conta.entry(c.map(|v| (v * 7.) as u8)).or_default(); e.0 += 1.; for i in 0..3 { e.1[i] += c[i] } }
    conta.into_values().max_by(|a, b| a.0.total_cmp(&b.0)).map_or([0.5; 3], |(n, s)| s.map(|v| v / n))
}
/// Every icon has its own spots, always the same.
fn seme(dati: &[u8]) -> u32 { dati.iter().fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(*b as u32)) % 9999 }

/// Squares per side of `copre`, the same as in the pixel style.
pub const PASSI: usize = 48;
/// How much rust there is at a point while it spreads, with `r` from 0 to 1: it starts at the edges and moves in patches.
pub fn copre(x: usize, y: usize, r: f32) -> f32 {
    static QUANDO: std::sync::LazyLock<Vec<f32>> = std::sync::LazyLock::new(|| (0..(PASSI + 1) * (PASSI + 1)).map(|i| {
        let (x, y) = ((i % (PASSI + 1)) as f32, (i / (PASSI + 1)) as f32);
        let m = PASSI as f32 / 2.;
        let bordo = ((x - m).abs().max((y - m).abs()) / m).powi(2);
        (1.6 * (1. - nube(x / 9., y / 9., 5)) - 0.1 - 0.35 * bordo).clamp(0., 1.)
    }).collect());
    let q = QUANDO[y * (PASSI + 1) + x];
    liscia(q, q + 0.2, r * 1.2)
}

const LATO: f32 = 330.;
/// The glossy filter: the drawing in relief with its own shape, or on a tile of its hue. The first image
/// is for when it's on, the third, a bit rusty and faded, for when it's off. The second is only faded and is used
/// between the two: it goes on top of the first, so it has no shadow. None if it can't be opened or is empty.
pub fn rilievo(dati: &[u8], piastrella: bool) -> Option<(usize, [Vec<u8>; 3])> {
    let z = disegna(dati, Z).or_else(|| immagine(dati))?;
    let (mut col, mut alfa) = leggi(&posa(&z, LATO)?);
    // the most common colour is the background, the rest is the drawing
    let fondo = colore_comune(col.iter().zip(&alfa).filter(|x| *x.1 > 0.9).map(|x| x.0));
    let gia_quadrata = alfa.iter().filter(|a| **a > 0.5).count() as f32 > 0.86 * LATO * LATO;
    let segno: Vec<f32> = if gia_quadrata || !piastrella {
        (0..N * N).map(|i| alfa[i] * liscia(0.10, 0.34, (0..3).map(|k| (col[i][k] - fondo[k]).abs()).fold(0., f32::max))).collect()
    } else {
        let (c, a) = leggi(&posa(&z, LATO * 0.7)?);
        // the same hue, dark or light enough for the drawing to stand out
        let viva = fondo.map(|v| v / fondo.into_iter().fold(0.15, f32::max));
        let tinta = if luma(fondo) > 0.42 { viva.map(|v| v * 0.3 + 0.015) } else { misto(viva, [1.; 3], 0.55).map(|v| v * 0.86) };
        col = c.into_iter().zip(&a).map(|(c, a)| misto(tinta, c, *a)).collect();
        alfa = quadrato(LATO, 98.);
        a
    };
    let segno = sfoca(&segno, 0.9);
    let lume: Vec<f32> = col.iter().zip(&alfa).map(|(c, a)| luma(*c) * a).collect();
    let p = Piastrella { g: sfoca(&alfa, 13.), bordo: sfoca(&alfa, 1.4), alto: sfoca(&segno, 2.6), ombra: sfoca(&segno, 7.), terra: sfoca(&alfa, 9.), lume: sfoca(&lume, 1.3), col, alfa, segno };
    let s = seme(dati);
    let mut scolorita = p.disegna(Some((s, false)));
    // the first one already has the shadow, and two together would be too dark
    for (q, a) in scolorita.chunks_exact_mut(4).zip(&p.alfa) { let k = liscia(0.6, 1., *a); for v in q { *v = (*v as f32 * k) as u8 } }
    Some((N, [p.disegna(None), scolorita, p.disegna(Some((s, true)))]))
}

struct Piastrella { col: Vec<Tinta>, alfa: Vec<f32>, segno: Vec<f32>, g: Vec<f32>, bordo: Vec<f32>, alto: Vec<f32>, ombra: Vec<f32>, terra: Vec<f32>, lume: Vec<f32> }
impl Piastrella {
    /// With a seed it's the one for off, with or without rust. RGBA with premultiplied alpha.
    fn disegna(&self, spenta: Option<(u32, bool)>) -> Vec<u8> {
        let punto = |i: usize| ((i % N) as f32, (i / N) as f32);
        // rust starts at the edges and forms patches
        let macchie = spenta.map(|(s, ruggine)| {
            if !ruggine { return (s, vec![0.; N * N], vec![0.; N * N]) }
            let m: Vec<f32> = (0..N * N).map(|i| {
                if self.alfa[i] == 0. { return 0. }
                let (x, y) = punto(i);
                let v = nube(x / 58., y / 58., s) * 0.72 + nube(x / 15., y / 15., s + 9) * 0.28 + nube(x / 13., y / 120., s + 31) * 0.1 + (1. - liscia(0.5, 0.98, self.g[i])) * 0.17 - self.alto[i] * 0.05; // less on the drawing, which has to stay recognisable
                liscia(0.67, 0.705, v)
            }).collect();
            (s, sfoca(&m, 1.1), m)
        });
        let alto: Vec<f32> = (0..N * N).map(|i| {
            let mut h = self.g[i] * 46. + self.bordo[i] * 3. + self.alto[i] * 11. + self.lume[i] * 2.;
            if let Some((s, morbide, _)) = &macchie && morbide[i] > 0.001 { let (x, y) = punto(i); h += morbide[i] * (nube(x / 7., y / 7., s + 50) * 5. + caso(x as i32, y as i32, *s) * 0.55 - 3.6) }
            h
        }).collect();
        let mut o = vec![0u8; N * N * 4];
        for i in N..N * N - N {
            let (x, y) = punto(i);
            let (fx, fy) = (x / N as f32, y / N as f32);
            let terra = if i >= 12 * N { self.terra[i - 12 * N] * 0.55 } else { 0. };
            let a = self.alfa[i];
            o[i * 4 + 3] = ((a + terra * (1. - a)) * 255.) as u8;
            if a == 0. { continue }
            let (nx, ny) = ((alto[i - 1] - alto[i + 1]) / 2., (alto[i - N] - alto[i + N]) / 2.);
            let nz = 1. / (nx * nx + ny * ny + 1.).sqrt();
            let (nx, ny) = (nx * nz, ny * nz);
            let (g, segno) = (self.g[i], self.segno[i]);
            let (mut c, mut r) = (self.col[i], 0.);
            if let Some((s, morbide, m)) = &macchie {
                r = m[i];
                c = misto(c, [luma(c); 3], 0.62).map(|v| v * (0.68 + 0.28 * nube(fx * 9., fy * 9., s + 70)));
                c = misto(c, [0.36, 0.2, 0.11], morbide[i] * 0.25 + 0.03);
                if r > 0. {
                    let t = ((nube(fx * 34., fy * 34., s + 90) * 0.65 + nube(fx * 7., fy * 7., s + 91) * 0.35 - 0.24) * 1.9).clamp(0., 1.) * 2.;
                    const MEDIO: Tinta = [0.45, 0.2, 0.09];
                    c = misto(c, if t < 1. { misto([0.17, 0.08, 0.045], MEDIO, t) } else { misto(MEDIO, [0.72, 0.4, 0.19], t - 1.) }, r);
                }
            }
            // the drawing casts a shadow on the tile
            let ombra = if i > 9 * N + 5 { (self.ombra[i - 9 * N - 5] * 1.25).min(1.) * (1. - segno) * 0.52 } else { 0. };
            let luce = (0.51 - 0.1 * fy + 0.857 * (0.7 * nz - 0.38 * nx - 0.6 * ny).max(0.)) * (1. - ombra);
            // the paint reflects light: a veil on the upper half, a line along the bevel, a thread of light at the bottom
            let curva = 0.47 - 0.64 * (fx - 0.42).powi(2);
            let velo = liscia(0.8, 0.93, g) * (1. - liscia(curva - 0.012, curva + 0.012, fy)) * (0.05 + 0.2 * liscia(0.5, 0.08, fy)) * (1. - segno * 0.55);
            let riga = liscia(0.6, 0.68, g) * (1. - liscia(0.74, 0.84, g)) * liscia(0.42, 0.75, -ny * 0.86 - nx * 0.5) * 0.72;
            let sotto = liscia(0.55, 0.7, g) * (1. - liscia(0.72, 0.9, g)) * liscia(0.4, 0.8, ny) * 0.16;
            let punta = (0.885 * nz - 0.24 * nx - 0.4 * ny).max(0.).powi(48);
            let b = (velo + riga + sotto + punta * 0.42) * (1. - r) * if macchie.is_some() { 0.6 } else { 1. } + r * punta * 0.05;
            for k in 0..3 { let v = c[k] * luce; o[i * 4 + k] = ((v + (1. - v).max(0.) * b).clamp(0., 1.) * a * 255.) as u8 }
        }
        o
    }
}

/// The other style: the icon's outline in squares, with a thick border, light from the top left and a stepped shadow.
/// On, faded and rusty as in `rilievo`.
pub fn pixel(dati: &[u8]) -> Option<(usize, [Vec<u8>; 3])> {
    const L: usize = 8; // side of a square
    const G: usize = N / L;
    let z = disegna(dati, Z).or_else(|| immagine(dati))?;
    let (col, alfa) = leggi(&posa(&z, 40. * L as f32)?);
    // each square takes its most common colour, so edges stay sharp
    let celle: Vec<Option<Tinta>> = (0..G * G).map(|q| {
        let mut m = [(0f32, [0f32; 3]); 216];
        let mut pieni = 0;
        for i in (0..L * L).map(|k| (q / G * L + k / L) * N + q % G * L + k % L).filter(|i| alfa[*i] > 0.5) {
            pieni += 1;
            let e = &mut m[col[i].iter().fold(0, |t, v| t * 6 + (v * 5.99) as usize)];
            e.0 += 1.;
            for k in 0..3 { e.1[k] += col[i][k] }
        }
        let (n, s) = m.into_iter().max_by(|a, b| a.0.total_cmp(&b.0))?;
        (pieni * 5 >= L * L * 2).then(|| s.map(|v| v / n))
    }).collect();
    let fondo = colore_comune(celle.iter().flatten());
    let piena = |x: i32, y: i32| (0..G as i32).contains(&x) && (0..G as i32).contains(&y) && celle[y as usize * G + x as usize].is_some();
    let segno = |x: i32, y: i32| piena(x, y) && { let c = celle[y as usize * G + x as usize].unwrap(); (0..3).any(|k| (c[k] - fondo[k]).abs() > 0.2) };
    // how many squares are left before the edge in one direction, up to 6
    let bordo = |x: i32, y: i32, dx: i32, dy: i32| (1..=6).find(|k| !piena(x + dx * k, y + dy * k)).unwrap_or(7);
    let s = seme(dati);
    let fai = |spenta: bool, arrugginita: bool| {
        let mut o = vec![0u8; N * N * 4];
        for q in 0..G * G {
            let (x, y) = ((q % G) as i32, (q / G) as i32);
            let c = if let Some(mut c) = celle[q] {
                let (fx, fy) = (x as f32, y as f32);
                if spenta { c = misto(c, [luma(c); 3], 0.62).map(|v| v * 0.8) }
                let (su, giu) = (bordo(x, y, -1, -1).min(bordo(x, y, 0, -1)).min(bordo(x, y, -1, 0)), bordo(x, y, 1, 1).min(bordo(x, y, 0, 1)).min(bordo(x, y, 1, 0)));
                // between one step and the next the squares alternate
                let scalino = giu * 2 - (x + y) % 2;
                let mut luce = match scalino { ..=2 => 0.45, 3 => 0.58, 4 => 0.7, 5 => 0.8, 6 => 0.9, _ => 1. };
                if !segno(x, y) { if segno(x, y - 1) || segno(x - 1, y - 1) { luce *= 0.6 } else if segno(x, y - 2) { luce *= 0.8 } }
                c = c.map(|v| v * luce);
                let ruggine = if arrugginita { nube(fx / 7.5, fy / 7.5, s) + if su.min(giu) <= 2 { 0.1 } else { 0. } - if segno(x, y) { 0.1 } else { 0. } } else { 0. };
                if ruggine > 0.63 { c = [[0.3, 0.13, 0.06], [0.48, 0.21, 0.09], [0.66, 0.34, 0.15]][(caso(x, y, s) * 3.) as usize % 3].map(|v| v * (0.55 + 0.45 * luce)) }
                else if su == 2 && giu > 4 { c = misto(c, [1.; 3], if spenta { 0.25 } else { 0.62 }) }
                else if su == 1 && giu > 3 { c = c.map(|v| v * 0.86) }
                c
            } else if (-2..=2).any(|dy| (-2..=2).any(|dx| dx * dx + dy * dy <= 5 && piena(x + dx, y + dy))) {
                // the border: almost black, with a hint of its hue to stand out from the dark background
                misto([0.035; 3], if spenta { [luma(fondo); 3] } else { fondo }, 0.16)
            } else { continue };
            for k in 0..L * L { let i = ((y as usize * L + k / L) * N + x as usize * L + k % L) * 4; for j in 0..3 { o[i + j] = (c[j].clamp(0., 1.) * 255.) as u8 } o[i + 3] = 255; }
        }
        o
    };
    Some((N, [fai(false, false), fai(true, false), fai(true, true)]))
}

#[cfg(test)]
mod prove {
    use super::*;
    #[test]
    fn stesso_filtro_per_svg_e_immagini() {
        let s = include_bytes!("../resources/hub.svg");
        let (n, [a, scolorita, spenta]) = rilievo(s, true).unwrap();
        let mut png = std::io::Cursor::new(vec![]);
        image::RgbaImage::from_raw(256, 256, svg(s, 256)).unwrap().write_to(&mut png, image::ImageFormat::Png).unwrap();
        let (_, [b, ..]) = rilievo(png.get_ref(), true).unwrap();
        assert_eq!((a.len(), b.len()), (n * n * 4, n * n * 4));
        assert!(a.iter().skip(3).step_by(4).filter(|x| **x > 200).count() > n * n / 5);
        let (n, [c, m, d]) = pixel(s).unwrap();
        assert!(c != d && m != c && m != d && c.len() == n * n * 4 && c.iter().zip(&d).skip(3).step_by(4).all(|(x, y)| x == y));
        assert!(c.chunks(4 * 8).all(|q| q.chunks(4).all(|p| p == &q[..4])) && pixel(b"no").is_none()); // whole squares
        for i in 0..PASSI * PASSI { let c = |r| copre(i % PASSI, i / PASSI, r); assert!(c(0.) == 0. && c(1.) > 0.999 && c(0.4) <= c(0.6)) }
        // without a tile the icon keeps its own shape
        let (_, [forma, ..]) = rilievo(s, false).unwrap();
        assert!(forma[(N * 40 + 40) * 4 + 3] < 128 && a[(N * 60 + 60) * 4 + 3] == 255 && forma != a);
        // off: same outline, duller colours
        let vivi = |v: &[u8]| v.chunks(4).map(|p| (p[..3].iter().max().unwrap() - p[..3].iter().min().unwrap()) as u64).sum::<u64>();
        assert!(a.iter().zip(&spenta).skip(3).step_by(4).all(|(x, y)| x == y) && vivi(&spenta) < vivi(&a));
        assert!(a.chunks(4).chain(spenta.chunks(4)).all(|p| p[..3].iter().all(|v| *v <= p[3])));
        // the middle one is the same as off where there's no rust
        let uguali = scolorita.chunks(4).zip(spenta.chunks(4)).filter(|(x, y)| x[3] == 255 && x == y).count();
        let pieni = spenta.chunks(4).filter(|p| p[3] == 255).count();
        assert!(uguali * 2 > pieni && uguali < pieni, "{uguali} su {pieni}");
        assert!(rilievo(b"non e' un'immagine", true).is_none());
    }
    /// Rebuilds resources/hub.ico: cargo test -p rustyhub icona_exe -- --ignored
    #[test]
    #[ignore]
    fn icona_exe() {
        use image::codecs::ico::{IcoEncoder, IcoFrame};
        let s = include_bytes!("../resources/hub.svg");
        let f: Vec<_> = [16u32, 24, 32, 48, 256].into_iter().map(|l| {
            let mut p = svg(s, l);
            for c in p.chunks_exact_mut(4) { let a = c[3] as u32; if a > 0 { for v in &mut c[..3] { *v = (*v as u32 * 255 / a).min(255) as u8 } } }
            IcoFrame::as_png(&p, l, l, image::ExtendedColorType::Rgba8).unwrap()
        }).collect();
        IcoEncoder::new(std::fs::File::create("resources/hub.ico").unwrap()).encode_images(&f).unwrap();
    }
}
