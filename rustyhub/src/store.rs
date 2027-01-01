//! The store page and each program's page. Part of `window`.
use super::*;
use crate::catalog::Voce;

/// How Rustyard groups programs. Empty: all.
const REPARTI: [(&str, &str); 7] = [("", "Tutte"), ("productivity", "Produttività"), ("system", "Sistema"), ("development", "Sviluppo"), ("terminal", "Terminale"), ("social", "Social"), ("games", "Giochi")];
fn chiave(id: &str) -> String { format!("rs:{id}") }

#[derive(Default)]
pub struct Vetrina {
    pub catalogo: Option<Catalogo>, pub cerco: bool, pub quando: Option<Instant>,
    reparto: &'static str, terminale: bool, trovate: Option<((String, &'static str, bool), Vec<usize>)>,
    importate: VecDeque<String>, // from an imported file, waiting for the catalogue
    pub coda: VecDeque<String>, pub in_corso: Option<String>, pub confermo: Option<String>, // to install; the current one; the one waiting for confirmation
    pub icone: BTreeSet<String>, // already requested
}

impl Vetrina { pub fn nuovo(&mut self, c: Catalogo) { self.catalogo = Some(c); self.trovate = None } }

/// Prepares the icons: a few at a time, so it doesn't take up the whole processor.
pub fn icone(dati: PathBuf, tx: mpsc::Sender<Arrivo>, ctx: Context) -> mpsc::Sender<(Voce, Stile)> {
    let (t, r) = mpsc::channel::<(Voce, Stile)>();
    let r = Arc::new(std::sync::Mutex::new(r));
    for _ in 0..3 {
        let (r, tx, ctx, dati) = (r.clone(), tx.clone(), ctx.clone(), dati.clone());
        std::thread::spawn(move || loop {
            let Ok((v, s)) = ({ let x = r.lock().unwrap().recv(); x }) else { return };
            let Some((n, [i, ..])) = v.immagine(&dati).and_then(|b| filtra(&b, s)) else { continue };
            // there are many: smaller than those of installed apps
            let (lato, come) = if s == Stile::Pixel { (n / 2, image::imageops::FilterType::Nearest) } else { (256, image::imageops::FilterType::Triangle) };
            let i = image::imageops::resize(&image::RgbaImage::from_raw(n as u32, n as u32, i).unwrap(), lato as u32, lato as u32, come);
            if tx.send(Arrivo::Vetrina(v.id, s, lato, i.into_raw())).is_err() { return }
            ctx.request_repaint();
        });
    }
    t
}

impl Finestra {
    pub fn nel_negozio(&self) -> bool { matches!(self.pagina, Pagina::Negozio | Pagina::Scheda(_)) }
    pub fn apri_negozio(&mut self, ctx: &Context) {
        self.vai(Pagina::Negozio);
        self.filtro.clear();
        self.vetrina.reparto = "";
        self.carica_negozio(ctx);
    }
    pub fn carica_negozio(&mut self, ctx: &Context) {
        if self.vetrina.cerco || self.vetrina.quando.is_some_and(|q| q.elapsed() < Duration::from_secs(3600)) { return }
        self.vetrina.cerco = true;
        let (t, c, d, vuoto) = (self.tx.clone(), ctx.clone(), self.dati.clone(), self.vetrina.catalogo.is_none());
        std::thread::spawn(move || {
            // the saved one shows at once, while the network answers
            if vuoto && let Some(v) = catalog::salvato(&d) { let _ = t.send(Arrivo::Salvate(v)); c.request_repaint(); }
            let _ = t.send(Arrivo::Negozio(catalog::carica(&d))); c.request_repaint();
        });
    }
    pub fn via_vetrina(&mut self) { self.icone.retain(|k, _| !k.starts_with("rs:")); self.vetrina.icone.clear(); }
    /// Among the added apps, if it's there.
    fn aggiunta(&self, v: &Voce) -> Option<String> { self.config.app.iter().find(|(_, a)| v.stessa(a)).map(|(k, _)| k.clone()) }

    /// The next in the queue, when nothing else is running.
    pub fn prossima(&mut self, ctx: &Context) {
        // while checking, the saved catalogue may still list a version Rustyard withdrew
        if self.lavoro.is_some() || self.vetrina.cerco { return }
        // new or vulnerable ones are asked about, as in the store
        if self.vetrina.confermo.is_none() && let Some(id) = self.vetrina.importate.pop_front() && let Some(v) = self.vetrina.catalogo.as_ref().and_then(|c| c.voci.iter().find(|v| v.id == id)) { if v.nuovo || v.vulnerabile { self.vetrina.confermo = Some(id) } else { self.vetrina.coda.push_back(id) } }
        let Some(id) = self.vetrina.coda.pop_front() else { return };
        let Some(v) = self.vetrina.catalogo.as_ref().and_then(|c| c.voci.iter().find(|v| v.id == id)).cloned() else { return };
        // earlier errors stay there to be read
        let prima = self.esito.take().filter(|e| e.0);
        // an app that is no longer on the PC goes back to its own place
        let k = self.aggiunta(&v).filter(|k| self.mancano.contains(k)).unwrap_or_else(|| { let mut k = id.clone(); while self.config.app.contains_key(&k) { k += "-rs" } k });
        let (t, c, d) = (self.tx.clone(), ctx.clone(), self.dati.clone());
        self.lavora(ctx, "Scarico…", v.peso, move |avanza| Arrivo::Aggiunta(v.installa(&d, &k, |f, n| { let _ = t.send(Arrivo::Fase(f, n)); c.request_repaint(); }, avanza)));
        self.vetrina.in_corso = Some(id);
        self.esito = prima;
    }
    pub fn installa_dallo_store(&mut self, ctx: &Context, id: Vec<String>) {
        if id.is_empty() { return }
        self.vetrina.importate = id.into();
        self.carica_negozio(ctx);
    }
    /// The name of the one being installed.
    pub fn in_corso(&self) -> Option<&str> { let id = self.vetrina.in_corso.as_ref()?; self.vetrina.catalogo.as_ref()?.voci.iter().find(|v| v.id == *id).map(|v| v.nome.as_str()) }
    fn accoda(&mut self, id: String) {
        if self.lavoro.is_none() { self.esito = None }
        if self.vetrina.in_corso.as_ref() != Some(&id) && !self.vetrina.coda.contains(&id) { self.vetrina.coda.push_back(id) }
    }
    fn tocca(&mut self, ctx: &Context, v: &Voce, g: Gesto) {
        match (g, self.aggiunta(v)) {
            (Gesto::Installa, _) if v.nuovo || v.vulnerabile => self.vetrina.confermo = Some(v.id.clone()),
            (Gesto::Installa, _) => self.accoda(v.id.clone()),
            (Gesto::Aggiorna, Some(k)) => self.aggiorna(ctx, &k, Some(v.id.clone())),
            (g, Some(k)) => self.fai(&format!("app:{k}"), g),
            _ => {}
        }
    }
    /// A program's buttons: install it, or open and update it if it's already there.
    fn comandi(&self, ui: &Ui, v: &Voce) -> (String, Vec<(Gesto, &str, f32)>) {
        if v.siamo_noi() || self.vetrina.in_corso.as_ref() == Some(&v.id) || self.vetrina.coda.contains(&v.id) { return (String::new(), vec![]) }
        let Some(k) = self.aggiunta(v).filter(|k| !self.mancano.contains(k)) else { return (chiave(&v.id), self.larghi(ui, vec![(Gesto::Installa, self.t("Installa"))])) };
        let mut b = vec![(Gesto::Apri, self.t("Apri"))];
        if self.nuove.contains_key(&k) && self.lavoro.is_none() { b.push((Gesto::Aggiorna, "")) }
        (format!("app:{k}"), self.larghi(ui, b))
    }
    /// Well-known apps for customizing Windows, as they look with the chosen icons. Without the catalogue there are none.
    pub fn icone_note(&mut self, ui: &Ui, mut o: Pos2, fine: f32) {
        self.carica_negozio(ui.ctx());
        let Some(cat) = self.vetrina.catalogo.take() else { return };
        for id in ["seelen-ui", "glazewm", "winrust", "frame-rust", "muelle"] {
            let Some(v) = cat.voci.iter().find(|v| v.id == id) else { continue };
            if o.x + 18. > fine { break }
            let z = Rect::from_center_size(o, vec2(36., 36.));
            self.mostra_icona(ui.painter(), v, z);
            ui.interact(z, ui.scope_id().with(("nota", id)), Sense::hover()).on_hover_text(&v.nome);
            o.x += 46.;
        }
        self.vetrina.catalogo = Some(cat);
    }
    fn mostra_icona(&mut self, p: &Painter, v: &Voce, z: Rect) {
        if self.vetrina.icone.insert(v.id.clone()) { let _ = self.chiedo_icona.send((v.clone(), self.stile)); }
        let k = chiave(&v.id);
        if self.icone.contains_key(&k) { self.icona(p, &k, z, true) }
    }
    /// How far along it is: text and bar. Empty if it isn't about this one.
    fn avanzamento(&self, ui: &Ui, v: &Voce, z: Rect) -> bool {
        let p = ui.painter().with_clip_rect(z.expand(2.).intersect(ui.clip_rect()));
        let scrivi = |t: String| { p.text(z.left_top(), Align2::LEFT_TOP, t, mono(12.5), self.col.tenue); };
        if self.vetrina.in_corso.as_ref() == Some(&v.id) && let Some((t, n, tutto)) = self.lavoro {
            scrivi(if tutto > 0 { format!("{} {} / {}", self.t(t), self.peso(n), self.peso(tutto)) } else { self.t(t).to_string() });
            self.barra(ui, Rect::from_min_max(pos2(z.left(), z.bottom() - 6.), z.right_bottom()), n, tutto);
        } else if self.vetrina.coda.contains(&v.id) { scrivi(self.t("In coda…").into()) } else if v.siamo_noi() { scrivi(self.t("Installata").into()) } else { return false }
        true
    }
    fn peso(&self, n: u64) -> String {
        let m = n as f64 / 1048576.;
        if m >= 9.95 { return mega(n) }
        let t = format!("{m:.1} MB");
        if self.config.generali.lingua == "it" { t.replace('.', ",") } else { t }
    }
    fn riquadro(&mut self, ui: &mut Ui, v: &Voce, lato: f32) {
        let c = self.col;
        let (z, r) = ui.allocate_exact_size(vec2(lato, ALTO), Sense::click());
        if !ui.is_rect_visible(z) { return }
        r.widget_info(|| WidgetInfo::labeled(Role::Button, true, &v.nome));
        let r = r.on_hover_cursor(CursorIcon::PointingHand);
        let p = ui.painter().with_clip_rect(z.intersect(ui.clip_rect()));
        p.rect(z, 16., c.tessera, Stroke::new(1., if r.has_focus() { c.chiaro } else if r.hovered() { c.grigio } else { c.linea }), StrokeKind::Inside);
        let k = 1. + 0.06 * ui.ctx().animate_bool(r.id.with("su"), r.hovered());
        self.mostra_icona(&p, v, Rect::from_center_size(pos2(z.center().x, z.top() + 104.), vec2(114., 114.) * k));
        let (id, mut b) = self.comandi(ui, v);
        // the first button stretches to fill the bottom
        if let Some((primo, altri)) = b.split_first_mut() { primo.2 = lato - 24. - altri.iter().map(|x| x.2 + 6.).sum::<f32>() }
        p.galley(z.min + vec2(14., 12.), p.layout_job(una_riga(&v.nome, grasso(14.), c.t, lato - 28.)), c.t);
        if let Some(s) = v.sostituisce.first() { p.galley(z.min + vec2(14., 31.), stretta(&p, s, c.tenue, lato - 25.), c.tenue); }
        self.avanzamento(ui, v, Rect::from_min_max(pos2(z.left() + 14., z.bottom() - 40.), pos2(z.right() - 14., z.bottom() - 13.)));
            for (e, n, destra) in [(self.t("Stelle"), self.migliaia(v.stelle), false), (self.t("Peso"), self.peso(v.peso), true)] {
                let (a, b) = (p.layout_no_wrap(e.into(), mono(12.), c.tenue), p.layout_no_wrap(n, punti(18.), c.t));
                let x = if destra { z.right() - 14. - a.size().x.max(b.size().x) } else { z.left() + 14. };
                p.galley(pos2(x, z.top() + 160.), a, c.tenue);
                p.galley(pos2(x, z.top() + 176.), b, c.t);
            }
        if let Some(g) = self.premi(ui, pos2(z.left() + 12., z.bottom() - 38.), &id, &v.nome, &b) { self.tocca(ui.ctx(), v, g) }
        else if r.clicked() { self.vai(Pagina::Scheda(v.id.clone())) }
    }
    /// Rows of tiles: only the visible ones are drawn.
    fn righe(&mut self, ui: &mut Ui, l: &[&Voce], massimo: usize) {
        let w = ui.available_width();
        let col = ((w + 12.) / STRETTO).floor().max(1.) as usize;
        let lato = (w - 12. * (col as f32 - 1.)) / col as f32;
        ui.spacing_mut().item_spacing = vec2(12., 12.);
        for r in l.chunks(col).take(massimo) {
            if ui.is_rect_visible(Rect::from_min_size(ui.cursor().min, vec2(w, ALTO))) { let z = ui.horizontal(|ui| for v in r { self.riquadro(ui, v, lato) }).response.rect; self.occupa(z, ui.clip_rect()) } else { ui.allocate_space(vec2(w, ALTO)); }
        }
    }
    fn reparti(&mut self, ui: &mut Ui) {
        let c = self.col;
        Frame::new().fill(c.tessera).stroke(Stroke::new(1., c.linea)).corner_radius(12).inner_margin(4).show(ui, |ui| ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(4., 4.);
            for (k, n) in REPARTI {
                let n = self.t(n).to_string();
                let g = ui.painter().layout_no_wrap(n.clone(), punti(20.), c.t);
                let (z, r) = ui.allocate_exact_size(vec2(g.size().x + 28., 34.), Sense::click());
                let r = r.on_hover_cursor(CursorIcon::PointingHand);
                let qui = self.vetrina.reparto == k;
                r.widget_info(|| WidgetInfo::selected(Role::Button, true, qui, &n));
                if qui { ui.painter().rect_filled(z, 8., c.scuro); }
                ui.painter().galley_with_override_text_color(z.center() - g.size() / 2., g, if qui { Color32::WHITE } else if r.hovered() || r.has_focus() { c.t } else { c.tenue });
                if r.clicked() { self.vetrina.reparto = k }
            }
        }));
        ui.add_space(8.);
    }
    fn dico(&self, ui: &mut Ui) { if let Some((male, t)) = &self.esito { self.pannello(ui, |ui| ui.label(RichText::new(self.t(t)).color(if *male { ERRORE } else { self.col.t }))); } }
    pub fn negozio(&mut self, ui: &mut Ui) {
        self.dico(ui);
        let Some(cat) = self.vetrina.catalogo.take() else {
            let mut ancora = false;
            self.pannello(ui, |ui| if self.vetrina.cerco { self.sotto(ui, self.t("Apro il catalogo…")) } else { ancora = ui.button(self.t("Riprova")).clicked() });
            if ancora { self.esito = None; self.carica_negozio(ui.ctx()) }
            return
        };
        self.reparti(ui);
        let cerco = (self.filtro.trim().to_lowercase(), self.vetrina.reparto, self.vetrina.terminale);
        if self.vetrina.trovate.as_ref().is_none_or(|t| t.0 != cerco) {
            let parole: Vec<&str> = cerco.0.split_whitespace().collect();
            let mut l: Vec<(u32, usize)> = cat.voci.iter().enumerate().filter(|(_, v)| (cerco.2 || v.finestra) && (cerco.1.is_empty() || v.categoria == cerco.1))
                .filter_map(|(i, v)| if parole.is_empty() { Some((0, i)) } else { Some((v.punti(&parole), i)).filter(|x| x.0 > 0) }).collect();
            l.sort_by_key(|x| (std::cmp::Reverse(x.0), x.1));
            if self.vetrina.trovate.is_some() { ui.scroll_to_rect(Rect::from_min_size(ui.min_rect().min, Vec2::ZERO), Some(Align::TOP)); }
            self.vetrina.trovate = Some((cerco, l.into_iter().map(|x| x.1).collect()));
        }
        let l: Vec<&Voce> = self.vetrina.trovate.as_ref().unwrap().1.iter().filter_map(|i| cat.voci.get(*i)).collect();
        if l.is_empty() { self.pannello(ui, |ui| self.sotto(ui, self.t("Nessun programma. Prova col nome di quello che vuoi sostituire."))) }
        self.righe(ui, &l, usize::MAX);
        ui.add_space(4.);
        Frame::new().fill(self.col.tessera).stroke(Stroke::new(1., self.col.linea)).corner_radius(12).inner_margin(Margin::symmetric(14, 9)).show(ui, |ui| ui.horizontal(|ui| {
            self.link(ui, "Rustyard", &format!("{} {}", l.len(), self.t("programmi da")), "rustyard.store", RUSTYARD, false, false);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if self.sw(ui, self.vetrina.terminale, self.t("Programmi da terminale")) { self.vetrina.terminale = !self.vetrina.terminale }
                self.piccolo(ui, self.t("Programmi da terminale"));
            });
        }));
        self.vetrina.catalogo = Some(cat);
    }
    pub fn scheda_negozio(&mut self, ui: &mut Ui, id: &str) {
        let Some(cat) = self.vetrina.catalogo.take() else {
            // arrived from an app's page: the catalogue may still have to be opened
            self.carica_negozio(ui.ctx());
            if !self.vetrina.cerco { return self.vai(Pagina::Negozio) }
            return self.pannello(ui, |ui| self.sotto(ui, self.t("Apro il catalogo…")));
        };
        let Some(v) = cat.voci.iter().find(|v| v.id == id) else { self.vetrina.catalogo = Some(cat); return self.vai(Pagina::Negozio) };
        let c = self.col;
        if ui.button(self.t("Indietro")).clicked() || self.vetrina.confermo.is_none() && ui.input(|i| i.key_pressed(Key::Escape)) { self.vai(Pagina::Negozio) }
        ui.add_space(4.);
        let (mut gesto, mut salva, mut pagina) = (None, false, false);
        let stretta = ui.available_width() < 640.;
        let lato = if stretta { 110. } else { 200. };
        let (chi, b) = self.comandi(ui, v);
        let mut icona = Rect::NOTHING;
        self.pannello(ui, |ui| ui.horizontal(|ui| {
            icona = ui.allocate_exact_size(vec2(lato, lato), Sense::hover()).0;
            ui.add_space(if stretta { 4. } else { 20. });
            ui.vertical(|ui| {
                self.titolo(ui, &v.nome);
                self.sotto(ui, &v.descrizione);
                ui.add_space(8.);
                if b.is_empty() {
                    let (z, _) = ui.allocate_exact_size(vec2(ui.available_width().min(420.), 30.), Sense::hover());
                    self.avanzamento(ui, v, z);
                } else { ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.;
                    if b[0].0 == Gesto::Installa { if ui.add(self.primo(b[0].1)).clicked() { gesto = Some(Gesto::Installa) } }
                    else { let (_, z) = ui.allocate_space(vec2(b.iter().map(|x| x.2 + 6.).sum::<f32>() - 6., 28.)); gesto = self.premi(ui, z.min, &chi, &v.nome, &b); }
                    salva = ui.add_enabled(self.lavoro.is_none() && !self.vetrina.cerco, Button::new(self.t("Scarica il file"))).on_hover_text(self.t("Lo salva in Download senza installarlo")).clicked();
                    pagina = ui.button("Rustyard").clicked();
                }); }
                ui.add_space(14.);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 30.;
                    for (e, n) in [(self.t("Stelle"), self.migliaia(v.stelle)), (self.t("Peso"), self.peso(v.peso)), ("Rust", format!("{}%", v.rust))] {
                        ui.vertical(|ui| { ui.spacing_mut().item_spacing.y = 0.; ui.label(RichText::new(e).size(13.).color(c.tenue)); ui.label(RichText::new(n).font(punti(32.))); });
                    }
                });
            });
        }));
        let p = ui.painter().clone();
        self.mostra_icona(&p, v, icona);
        self.dico(ui);
        self.pannello(ui, |ui| {
            self.capitolo(ui, self.t("Informazioni"));
            if v.vulnerabile { ui.label(RichText::new(self.t("Questa versione usa componenti con vulnerabilità note.")).color(ERRORE)); }
            if v.nuovo { ui.label(RichText::new(self.t("Progetto nuovo: lo usano ancora in pochi.")).color(c.chiaro)); }
            let mut t = format!("{} {}", self.t("Versione"), v.versione.trim_start_matches('v'));
            t += " · "; t += if v.licenza.is_empty() { self.t("Licenza sconosciuta") } else { &v.licenza };
            if !v.sostituisce.is_empty() { t += &format!(" · {} {}", self.t("Sostituisce"), v.sostituisce[..v.sostituisce.len().min(3)].join(", ")) }
            ui.label(RichText::new(t).size(12.5).color(c.tenue));
            ui.spacing_mut().item_spacing.y = 2.;
            let progetto = format!("https://github.com/{}", v.progetto);
            for (n, u, globo) in [(self.t("Pagina del progetto"), &progetto, false), (self.t("Sito"), &v.sito, true)] {
                // many projects give their GitHub page as their website
                if u.is_empty() || globo && u.trim_end_matches('/').eq_ignore_ascii_case(&progetto) { continue }
                ui.horizontal(|ui| self.link(ui, n, "", u.trim_start_matches("https://").trim_end_matches('/'), u, globo, false));
            }
        });
        let altri: Vec<&Voce> = cat.voci.iter().filter(|x| x.id != v.id && x.finestra && x.sostituisce.iter().any(|s| v.sostituisce.contains(s))).take(8).collect();
        if !altri.is_empty() { Frame::new().fill(c.tessera).stroke(Stroke::new(1., c.linea)).corner_radius(16).inner_margin(Margin::symmetric(28, 24)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(self.t("Fanno lo stesso")).font(grasso(14.)));
            ui.add_space(4.);
            self.righe(ui, &altri, 1);
        }); }
        if let Some(g) = gesto { self.tocca(ui.ctx(), v, g) }
        if pagina { ui.ctx().open_url(OpenUrl::new_tab(v.pagina())) }
        if salva {
            let x = v.clone();
            self.lavora(ui.ctx(), "Scarico…", v.peso, move |a| Arrivo::Salvato(x.salva(a)));
            self.vetrina.in_corso = Some(v.id.clone());
        }
        self.vetrina.catalogo = Some(cat);
    }
    /// New projects and those with known vulnerabilities need more than one click.
    pub fn domanda_negozio(&mut self, ctx: &Context) {
        let Some(id) = self.vetrina.confermo.clone() else { return };
        let Some(v) = self.vetrina.catalogo.as_ref().and_then(|c| c.voci.iter().find(|v| v.id == id)) else { self.vetrina.confermo = None; return };
        let c = self.col;
        let r = Modal::new(Id::unique("domanda-negozio")).frame(Frame::new().fill(c.tessera).stroke(Stroke::new(1., c.linea)).corner_radius(16).inner_margin(24)).show(ctx, |ui| {
            ui.set_width((ui.ctx().content_rect().width() - 90.).min(440.));
            ui.label(RichText::new(format!("{} {}?", self.t("Installare"), v.nome)).font(grasso(18.)));
            ui.add_space(8.);
            self.sotto(ui, if v.vulnerabile { self.t("Questa versione usa componenti con vulnerabilità note.") } else { self.t("Progetto nuovo: lo usano ancora in pochi.") });
            self.sotto(ui, self.t("Installalo solo se ti fidi di chi l’ha fatto."));
            ui.add_space(12.);
            ui.horizontal(|ui| if ui.add(self.primo(self.t("Installa"))).clicked() { Some(true) } else if ui.button(self.t("Non ora")).clicked() { Some(false) } else { None }).inner
        });
        let Some(si) = r.inner.or_else(|| ctx.input(|i| i.key_pressed(Key::Escape)).then_some(false)) else { return };
        self.vetrina.confermo = None;
        if si { self.accoda(id) }
    }
}
