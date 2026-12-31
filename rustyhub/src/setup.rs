//! The installer's window. When it's done it opens the installed RustyHub.
use super::*;
use crate::install;
use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_ICONQUESTION, MB_YESNO};

struct Installatore { lingua: String, col: Colori, icona: TextureHandle, esito: Option<mpsc::Receiver<Result<(), String>>>, errore: Option<String> }

fn fai() -> Result<(), String> {
    install::installa()?;
    std::process::Command::new(install::programma()).arg("--apri").spawn().map(|_| ()).map_err(|_| "RustyHub è installato, ma non si apre. Prova dal menu Start.".into())
}

pub fn apri() {
    let lingua = install::lingua();
    let l = lingua.clone();
    let opz = eframe::NativeOptions {
        viewport: ViewportBuilder::default().with_title("RustyHub").with_inner_size([520., 400.]).with_resizable(false).with_maximize_button(false).with_icon(IconData { rgba: icons::svg(HUB, 64), width: 64, height: 64 }),
        centered: true, ..Default::default()
    };
    let r = eframe::run_native("RustyHub Setup", opz, Box::new(|cc| {
        cc.egui_ctx.set_fonts(caratteri());
        let icona = trama(&cc.egui_ctx, "hub", 160, &icons::svg(HUB, 160));
        Ok(Box::new(Installatore { lingua: l, col: Colori::da(&PALETTE[0].1.map(String::from)), icona, esito: None, errore: None }))
    }));
    // without the graphics driver there's no window: a plain Windows question instead
    if r.is_err() && install::messaggio(traduci(&lingua, "Vuoi installare RustyHub?"), MB_YESNO | MB_ICONQUESTION) && let Err(e) = fai() { install::messaggio(traduci(&lingua, &e), MB_ICONERROR); }
}

impl Installatore { fn t<'a>(&self, s: &'a str) -> &'a str { traduci(&self.lingua, s) } }
impl eframe::App for Installatore {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let (c, ctx) = (self.col, ui.ctx().clone());
        match self.esito.as_ref().map(|r| r.try_recv()) {
            Some(Ok(Ok(()))) => return ctx.send_viewport_cmd(ViewportCommand::Close),
            Some(Ok(Err(e))) => { self.esito = None; self.errore = Some(e) }
            _ => {}
        }
        stile_base(&ctx, c);
        ui.painter().rect_filled(ctx.content_rect(), 0., c.fondo);
        let (mut va, mut via) = (false, false);
        Frame::new().inner_margin(32).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 18.;
                ui.image((self.icona.id(), vec2(80., 80.)));
                ui.vertical(|ui| {
                    ui.label(RichText::new("RustyHub").font(punti(40.)));
                    ui.label(RichText::new(format!("{} {}", self.t("Versione"), env!("CARGO_PKG_VERSION"))).color(c.tenue));
                });
            });
            ui.add_space(22.);
            ui.label(self.t("Le tue app e mod in Rust, in un posto solo."));
            ui.add_space(12.);
            ui.label(RichText::new(self.t("Si installa solo per te, senza permessi di amministratore, in:")).color(c.tenue));
            ui.label(RichText::new(install::programma().parent().unwrap().display().to_string()).size(12.5).color(c.tenue));
            ui.add_space(12.);
            ui.label(RichText::new(self.errore.as_deref().map_or("", |e| self.t(e))).color(ERRORE));
            ui.with_layout(Layout::bottom_up(Align::Min), |ui| ui.horizontal(|ui| {
                let lavora = self.esito.is_some();
                va = ui.add_enabled(!lavora, Button::new(RichText::new(self.t(if lavora { "Installo…" } else { "Installa" })).font(grasso(14.)).color(c.fondo)).fill(c.chiaro).stroke(Stroke::NONE).min_size(vec2(150., 38.))).clicked();
                via = ui.add_enabled(!lavora, Button::new(self.t("Annulla")).min_size(vec2(100., 38.))).clicked();
            }));
        });
        if va {
            let (t, r) = mpsc::channel();
            let x = ctx.clone();
            std::thread::spawn(move || { let _ = t.send(fai()); x.request_repaint(); });
            self.errore = None;
            self.esito = Some(r);
        }
        if via { ctx.send_viewport_cmd(ViewportCommand::Close) }
    }
}
