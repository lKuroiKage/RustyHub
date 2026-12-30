//! Lo sfondo a pixel: quadretti, pochi colori piatti e scacchi tra l'uno e l'altro. È Design/SfondoPixel.html, stile Notte.
//! Il cielo fa lo stesso sulla scheda video, in cielo.rs.
use eframe::egui::{Color32, ColorImage};

/// Lato di un quadretto, scelto dall'utente.
pub const LATO: f32 = 3.;
pub type Tinte = [[f32; 3]; 11];
const PESI: [f32; 3] = [0.35, 0.5, 0.15];
fn luce(c: [f32; 3]) -> f32 { (0..3).map(|i| c[i] * PESI[i]).sum() }

/// I colori della palette e i passaggi tra loro, da 0 a 255.
pub fn tinte([scuro, principale, chiaro, grigio, fondo]: [Color32; 5]) -> Tinte {
    let m = |a: Color32, b: Color32, k: f32| std::array::from_fn(|i| { let (a, b) = (a.to_array()[i] as f32, b.to_array()[i] as f32); a + (b - a) * k });
    [m(fondo, scuro, 0.), m(fondo, scuro, 0.3), m(fondo, scuro, 0.62), m(fondo, scuro, 1.), m(scuro, principale, 0.5), m(scuro, principale, 1.), m(principale, chiaro, 0.5), m(principale, chiaro, 1.), m(fondo, grigio, 0.14), m(fondo, grigio, 0.26), m(fondo, grigio, 0.42)]
}
/// Dove ci sono riquadri lo sfondo si abbassa, così non disturba. Rettangoli [x0, y0, x1, y1] in pixel dall'angolo della
/// finestra; a `sfuma` pixel di distanza la luce torna piena. In cielo.rs c'è lo stesso conto per la scheda video.
#[derive(Clone, Default, PartialEq)]
pub struct Calma { pub zone: Vec<[f32; 4]>, pub sfuma: f32 }
pub const ZONE: usize = 4;
pub const RESTA: f32 = 0.22;
/// Sotto questa luce non cambia niente: grigi e neri restano come sono.
pub const SOGLIA: f32 = 40.;
impl Calma {
    fn forza(&self, x: f32, y: f32) -> f32 {
        self.zone.iter().map(|[x0, y0, x1, y1]| {
            let t = ((x0 - x).max(x - x1).max(0.).hypot((y0 - y).max(y - y1).max(0.)) / self.sfuma).min(1.);
            RESTA + (1. - RESTA) * t * t * (3. - 2. * t)
        }).fold(1., f32::min)
    }
}
/// L'immagine che copre un'area di `area` pixel, un pixel per quadretto. `colora` le dà la palette. Senza `tinte` restano
/// i suoi colori, solo ridotti di numero.
pub fn quadretti(foto: &ColorImage, area: [f32; 2], lato: f32, colora: impl Fn(&ColorImage) -> ColorImage, tinte: Option<&Tinte>) -> ColorImage {
    scacchi(&riduci(foto, area, lato, colora), lato, tinte, &Calma::default())
}
/// La parte lenta: la foto ridotta a un pixel per quadretto, con tutti i suoi colori.
pub fn riduci(foto: &ColorImage, area: [f32; 2], lato: f32, colora: impl Fn(&ColorImage) -> ColorImage) -> ColorImage {
    let ([fw, fh], punti) = (foto.resolution(), foto.pixels());
    let k = (area[0] / fw as f32).max(area[1] / fh as f32);
    let [w, h] = area.map(|v| (v / lato).ceil().max(1.) as usize);
    let tratti = |n: usize, area: f32, f: usize| -> Vec<(usize, usize)> { (0..n).map(|i| {
        let da = |i: usize| (((i as f32 * lato - (area - f as f32 * k) / 2.) / k).max(0.) as usize).min(f - 1);
        (da(i), da(i + 1).max(da(i) + 1))
    }).collect() };
    let (colonne, righe) = (tratti(w, area[0], fw), tratti(h, area[1], fh));
    let mut o = ColorImage::filled([w, h], Color32::TRANSPARENT);
    let mut d = o.pixels_mut().iter_mut();
    for (y0, y1) in righe { for (x0, x1) in &colonne {
        let (mut s, mut peso, mut alfa) = ([0f32; 3], 0., 0.);
        for p in (y0..y1).flat_map(|y| &punti[y * fw + x0..y * fw + x1]) {
            let a = p.a() as f32 / 255.;
            if a == 0. { continue }
            // i punti chiari pesano di più, così le linee sottili non spariscono
            let c = [p.r(), p.g(), p.b()].map(|v| v as f32 / a);
            let q = a * (0.08 + (luce(c) / 255.).powi(2) * 2.5);
            for i in 0..3 { s[i] += c[i] * q }
            peso += q;
            alfa += a;
        }
        let d = d.next().unwrap();
        if alfa * 2. > ((y1 - y0) * (x1 - x0)) as f32 { let [r, g, b] = s.map(|v| (v / peso) as u8); *d = Color32::from_rgb(r, g, b) }
    } }
    colora(&o)
}
/// La parte veloce: pochi colori e scacchi. Si rifà quando si spostano i riquadri.
pub fn scacchi(ridotta: &ColorImage, lato: f32, tinte: Option<&Tinte>, calma: &Calma) -> ColorImage {
    let (mut o, w) = (ridotta.clone(), ridotta.width());
    // a fette, una per core: a schermo intero altrimenti si sente
    let core = std::thread::available_parallelism().map_or(1, |n| n.get().min(8));
    let fetta = (o.height().div_ceil(core) * w).max(1);
    std::thread::scope(|s| for (n, f) in o.pixels_mut().chunks_mut(fetta).enumerate() { s.spawn(move || tingi(f, n * fetta, w, lato, tinte, calma)); });
    o
}
fn tingi(fetta: &mut [Color32], da: usize, w: usize, lato: f32, tinte: Option<&Tinte>, calma: &Calma) {
    for (i, p) in fetta.iter_mut().enumerate().map(|(i, p)| (da + i, p)).filter(|x| x.1.a() > 0) {
        let mut c = [p.r(), p.g(), p.b()].map(|v| v as f32);
        let mut l = luce(c);
        if l > SOGLIA && !calma.zone.is_empty() {
            let k = (SOGLIA + (l - SOGLIA) * calma.forza(((i % w) as f32 + 0.5) * lato, ((i / w) as f32 + 0.5) * lato)) / l;
            c = c.map(|v| v * k);
            l *= k;
        }
        let z = if l > 38. { ((i % w + i / w) % 2) as f32 - 0.5 } else { 0. };
        let [r, g, b] = match tinte {
            Some(t) => {
                let c: [f32; 3] = std::array::from_fn(|i| c[i] + z * (8. + l * 0.3).min(34.) * [1., 0.8, 0.6][i]);
                let lontano = |t: &[f32; 3]| luce(std::array::from_fn(|i| (t[i] - c[i]).powi(2)));
                *t.iter().min_by(|a, b| lontano(a).total_cmp(&lontano(b))).unwrap()
            }
            None => c.map(|v| ((v + z * 18.) / 36.43).round().clamp(0., 7.) * 36.43),
        };
        *p = Color32::from_rgb(r as u8, g as u8, b as u8);
    }
}

#[cfg(test)]
mod prove {
    use super::*;
    #[test]
    fn pochi_colori_e_stessa_forma() {
        let mut f = ColorImage::filled([300, 200], Color32::TRANSPARENT);
        for (i, p) in f.pixels_mut().iter_mut().enumerate().skip(300 * 100) { *p = Color32::from_rgb((i % 300 / 2) as u8 + 60, 70, 20) }
        let t = tinte(["#6a2b09", "#c5620b", "#fcb861", "#6f7781", "#040404"].map(|x| Color32::from_hex(x).unwrap()));
        for lato in [3., 5.] {
            let o = quadretti(&f, [901., 600.], lato, |i| i.clone(), Some(&t));
            let [w, h] = o.resolution();
            assert_eq!([w, h], [(901f32 / lato).ceil() as usize, (600. / lato) as usize]);
            assert!(o.pixels()[..w * (h / 2 - 1)].iter().all(|p| *p == Color32::TRANSPARENT) && o.pixels()[w * (h / 2 + 1)..].iter().all(|p| p.a() == 255));
            assert!(o.pixels().iter().filter(|p| p.a() > 0).all(|p| t.iter().any(|t| t.map(|v| v as u8) == [p.r(), p.g(), p.b()])));
        }
        // vicino ai riquadri si abbassa, lontano resta uguale; grigi e neri non cambiano mai
        let mezza = ColorImage::new([200, 2], (0..400).map(|i| if i < 200 { Color32::from_rgb(252, 184, 97) } else { Color32::from_rgb(30, 32, 34) }).collect());
        let calma = Calma { zone: vec![[0., 0., 60., 6.]], sfuma: 90. };
        let (prima, dopo) = (scacchi(&mezza, 3., Some(&t), &Calma::default()), scacchi(&mezza, 3., Some(&t), &calma));
        let l = |i: &ColorImage, x: usize, y: usize| { let p = i.pixels()[y * 200 + x]; luce([p.r(), p.g(), p.b()].map(|v| v as f32)) };
        assert!((0..20).all(|x| l(&dopo, x, 0) < l(&prima, x, 0) * 0.6));
        assert!((51..200).all(|x| l(&dopo, x, 0) == l(&prima, x, 0)) && (0..200).all(|x| l(&dopo, x, 1) == l(&prima, x, 1)));
        // una foto blu con i suoi colori resta blu, e una minuscola non dà problemi
        let blu = ColorImage::filled([4, 4], Color32::from_rgb(20, 40, 200));
        let o = quadretti(&blu, [1920., 1080.], 3., |i| i.clone(), None);
        assert!(o.resolution() == [640, 360] && o.pixels().iter().all(|p| p.b() > 150 && p.r() < 60));
    }
}
