//! A theme in a single image: the PNG shows how it looks, and carries background and palette inside.
use crate::{app::sha256, sky, config::{Generali, Stile}, pixels};
use eframe::egui::{Color32, ColorImage};
use image::{ImageFormat, ImageReader, Limits, Rgba, RgbaImage, imageops};
use rustyhub_mod::serde_json;
use serde::{Deserialize, Serialize};
use std::{io::Cursor, path::Path};

const FIRMA: &[u8] = b"\x89PNG\r\n\x1a\n";
/// A private, optional chunk: other programs ignore it.
const PEZZO: &[u8; 4] = b"ruSt";
const MASSIMO: u64 = 64 << 20;
const LATI: (u32, u32) = (1600, 900);

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Tema { pub palette: [String; 5], pub ricolora: bool, pub cielo: bool, #[serde(default, alias = "pixel")] pub icone: Stile, #[serde(default)] pub sfondo_pixel: bool }
/// A theme to confirm. Without a background it uses RustyHub's.
pub struct Letto { pub tema: Tema, pub sfondo: Option<Vec<u8>>, pub anteprima: ColorImage }

fn crc(d: &[u8]) -> u32 { !d.iter().fold(!0u32, |c, b| (0..8).fold(c ^ *b as u32, |c, _| if c & 1 == 1 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 })) }
fn pezzi(png: &[u8]) -> Option<Vec<(usize, &[u8], &[u8])>> {
    let (mut o, mut i) = (vec![], FIRMA.len());
    if !png.starts_with(FIRMA) { return None }
    while i < png.len() {
        let n = u32::from_be_bytes(png.get(i..i + 4)?.try_into().ok()?) as usize;
        let fine = i.checked_add(12)?.checked_add(n)?;
        let p = png.get(i..fine)?;
        o.push((i, &p[4..8], &p[8..8 + n]));
        if &p[4..8] == b"IEND" { return Some(o) }
        i = fine;
    }
    None
}
fn metti(png: &[u8], t: &Tema, sfondo: Option<&[u8]>) -> Option<Vec<u8>> {
    let fine = pezzi(png)?.last()?.0;
    let j = serde_json::to_vec(t).ok()?;
    let mut d = PEZZO.to_vec();
    d.extend((j.len() as u32).to_be_bytes());
    d.extend(j);
    d.extend(sfondo.unwrap_or_default());
    Some([&png[..fine], &(d.len() as u32 - 4).to_be_bytes(), &d, &crc(&d).to_be_bytes(), &png[fine..]].concat())
}
fn togli(png: &[u8]) -> Option<(Tema, Option<Vec<u8>>)> {
    let d = pezzi(png)?.into_iter().find(|p| p.1 == PEZZO)?.2;
    let n = u32::from_be_bytes(d.get(..4)?.try_into().ok()?) as usize;
    let t: Tema = serde_json::from_slice(d.get(4..n.checked_add(4)?)?).ok()?;
    if !t.palette.iter().all(|c| c.len() == 7 && c.starts_with('#') && Color32::from_hex(c).is_ok()) { return None }
    let s = &d[4 + n..];
    Some((t, (!s.is_empty()).then(|| s.to_vec())))
}
/// The file comes from others: no huge images and only the expected formats.
fn apri(d: &[u8]) -> Option<(RgbaImage, &'static str)> {
    let mut r = ImageReader::new(Cursor::new(d)).with_guessed_format().ok()?;
    let est = match r.format()? { ImageFormat::Png => "png", ImageFormat::Jpeg => "jpg", _ => return None };
    let mut l = Limits::default();
    (l.max_image_width, l.max_image_height, l.max_alloc) = (Some(8192), Some(8192), Some(300 << 20));
    r.limits(l);
    Some((r.decode().ok()?.into_rgba8(), est))
}

fn rgba(i: &ColorImage) -> RgbaImage { RgbaImage::from_raw(i.resolution()[0] as u32, i.resolution()[1] as u32, i.pixels().iter().flat_map(|p| p.to_srgba_unmultiplied()).collect()).unwrap() }
/// How it looks in RustyHub, with the five colours at the bottom.
fn anteprima(vista: &ColorImage, colori: [Color32; 5], con_cielo: bool, pixel: Option<Option<&pixels::Tinte>>) -> RgbaImage {
    let ((l, a), [scuro, principale, chiaro, _, fondo]) = (LATI, colori);
    let mut o = RgbaImage::from_pixel(l, a, Rgba(fondo.to_array()));
    if con_cielo { imageops::replace(&mut o, &sky::quadro(l, a / 2, [scuro, principale, chiaro, fondo]), 0, 0) }
    let v = rgba(vista);
    let k = (l as f32 / v.width() as f32).max(a as f32 / v.height() as f32);
    let (x, y) = ((v.width() as f32 * k).round() as u32, (v.height() as f32 * k).round() as u32);
    imageops::overlay(&mut o, &imageops::resize(&v, x, y, imageops::FilterType::Triangle), (l as i64 - x as i64) / 2, (a as i64 - y as i64) / 2);
    if let Some(tinte) = pixel {
        let q = pixels::quadretti(&ColorImage::from_rgba_unmultiplied([l as usize, a as usize], &o), [l as f32, a as f32], pixels::LATO, |i| i.clone(), tinte);
        o = RgbaImage::from_fn(l, a, |x, y| Rgba(q.pixels()[y as usize / 3 * q.resolution()[0] + x as usize / 3].to_array()));
    }
    for (i, c) in colori.into_iter().enumerate() {
        let (cx, cy) = (76. + i as f32 * 72., a as f32 - 76.);
        for (r, c) in [(31., Color32::from_rgb(244, 241, 236)), (28., c)] {
            for (px, py) in (cy as u32 - 34..cy as u32 + 34).flat_map(|y| (cx as u32 - 34..cx as u32 + 34).map(move |x| (x, y))) {
                let k = (r - (px as f32 + 0.5 - cx).hypot(py as f32 + 0.5 - cy) + 0.5).clamp(0., 1.);
                let p = o.get_pixel_mut(px, py);
                for n in 0..3 { p[n] = (p[n] as f32 * (1. - k) + c.to_array()[n] as f32 * k).round() as u8 }
            }
        }
    }
    o
}

/// `foto` is the background as it is, `vista` the one with the palette's colours.
/// The background is written from scratch: the photo's hidden data, such as its location, stays behind.
pub fn esporta(g: &Generali, foto: &ColorImage, vista: &ColorImage, colori: [Color32; 5], dest: &Path) -> Result<(), String> {
    let no = || "Non riesco a preparare l’immagine.".to_string();
    let mut b = Cursor::new(vec![]);
    let mia = Path::new(&g.sfondo).is_file();
    if mia {
        let f = rgba(foto);
        if f.pixels().all(|p| p[3] == 255) { image::DynamicImage::ImageRgba8(f).into_rgb8().write_with_encoder(image::codecs::jpeg::JpegEncoder::new_with_quality(&mut b, 90)) } else { f.write_to(&mut b, ImageFormat::Png) }.map_err(|_| no())?;
    }
    let mut png = Cursor::new(vec![]);
    image::DynamicImage::ImageRgba8(anteprima(vista, colori, g.cielo, g.sfondo_pixel.then_some(g.con_palette().then_some(&pixels::tinte(colori))))).into_rgb8().write_to(&mut png, ImageFormat::Png).map_err(|_| no())?;
    let t = Tema { palette: g.palette.clone(), ricolora: g.ricolora, cielo: g.cielo, icone: g.icone, sfondo_pixel: g.sfondo_pixel };
    std::fs::write(dest, metti(&png.into_inner(), &t, mia.then_some(b.get_ref().as_slice())).ok_or_else(no)?).map_err(|_| "Non riesco a scrivere sul disco.".into())
}
/// Any image can be a background: this is where a theme is told apart.
pub fn contiene(f: &Path) -> bool { std::fs::metadata(f).is_ok_and(|m| m.len() <= MASSIMO) && std::fs::read(f).is_ok_and(|d| togli(&d).is_some()) }
pub fn leggi(f: &Path) -> Result<Letto, String> {
    let no = "Questa immagine non contiene un tema. Se arriva da una chat, fattela mandare come file.";
    if std::fs::metadata(f).map_or(0, |m| m.len()) > MASSIMO { return Err("Il file è troppo grande.".into()) }
    let d = std::fs::read(f).map_err(|_| no)?;
    let (tema, sfondo) = togli(&d).ok_or(no)?;
    if sfondo.as_ref().is_some_and(|s| apri(s).is_none()) { return Err(no.into()) }
    let i = imageops::thumbnail(&apri(&d).ok_or(no)?.0, 960, 540);
    Ok(Letto { tema, sfondo, anteprima: ColorImage::from_rgba_unmultiplied([960, 540], &i) })
}
/// Stores the background and changes the settings.
pub fn usa(dati: &Path, l: Letto, g: &mut Generali) -> Result<(), String> {
    let mut sfondo = String::new();
    if let Some(s) = l.sfondo {
        let f = dati.join("temi").join(format!("{}.{}", &sha256(&s)[..16], if s.starts_with(FIRMA) { "png" } else { "jpg" }));
        std::fs::create_dir_all(dati.join("temi")).and_then(|_| std::fs::write(&f, &s)).map_err(|_| "Non riesco a scrivere sul disco.")?;
        sfondo = f.display().to_string();
    }
    (g.palette, g.ricolora, g.cielo, g.icone, g.sfondo_pixel, g.sfondo) = (l.tema.palette, l.tema.ricolora, l.tema.cielo, l.tema.icone, l.tema.sfondo_pixel, sfondo);
    Ok(())
}

#[cfg(test)]
mod prove {
    use super::*;
    use crate::config::PALETTE;
    #[test]
    fn va_e_torna() {
        assert_eq!(crc(b"IEND"), 0xae42_6082);
        let d = std::env::temp_dir().join(format!("rustyhub-tema-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let (orig, f) = (d.join("mia foto.jpg"), d.join("tema.png"));
        std::fs::write(&orig, "c'è").unwrap();
        let mut foto = ColorImage::filled([320, 200], Color32::from_rgb(200, 40, 40));
        let mut g = Generali { palette: PALETTE[2].1.map(String::from), sfondo: orig.display().to_string(), ricolora: false, icone: Stile::Lucida, sfondo_pixel: true, ..Default::default() };
        let c = PALETTE[2].1.map(|x| Color32::from_hex(x).unwrap());
        for (caso, est) in [("opaca", "jpg"), ("trasparente", "png"), ("quella di RustyHub", "")] {
            if est == "png" { foto.pixels_mut()[0] = Color32::TRANSPARENT }
            if est.is_empty() { g.sfondo.clear() }
            esporta(&g, &foto, &foto, c, &f).unwrap();
            let b = std::fs::read(&f).unwrap();
            assert!(contiene(&f));
            assert_eq!(image::load_from_memory(&b).unwrap().width(), 1600, "{caso}"); // it's still a normal image
            assert!(!b.windows(8).any(|x| x == b"mia foto"), "{caso}");
            let mut nuove = Generali { lingua: "en".into(), ..Default::default() };
            usa(&d, leggi(&f).ok().unwrap(), &mut nuove).unwrap();
            assert_eq!((&nuove.palette, nuove.ricolora, nuove.icone, nuove.sfondo_pixel, nuove.lingua.as_str()), (&g.palette, false, Stile::Lucida, true, "en"), "{caso}");
            assert_eq!(Path::new(&nuove.sfondo).extension().map_or("", |e| e.to_str().unwrap()), est);
            if !est.is_empty() { assert_eq!(image::open(&nuove.sfondo).unwrap().height(), 200, "{caso}") }
            // damaged or cut at any point: an error, never a crash
            for n in (0..b.len()).step_by(b.len() / 40) { assert!(togli(&b[..n]).is_none()) }
        }
        let mut png = Cursor::new(vec![]);
        RgbaImage::new(2, 2).write_to(&mut png, ImageFormat::Png).unwrap();
        let png = png.into_inner();
        let t = |x: &str| Tema { palette: [x, "#000000", "#000000", "#000000", "#000000"].map(String::from), ricolora: true, cielo: true, icone: Stile::Cubik, sfondo_pixel: false };
        std::fs::write(&f, &png).unwrap();
        assert!(leggi(&f).is_err() && !contiene(&f)); // without a theme
        std::fs::write(&f, metti(&png, &t("rosso"), None).unwrap()).unwrap();
        assert!(leggi(&f).is_err());
        std::fs::write(&f, metti(&png, &t("#ffffff"), Some(b"MZ un programma")).unwrap()).unwrap();
        assert!(leggi(&f).is_err());
        std::fs::remove_dir_all(d).unwrap();
    }
}
