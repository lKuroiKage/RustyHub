//! After importing: what the file holds, to choose what to keep. Before exporting: which apps' settings to take. Part of `window`.
use super::*;

/// `id` is "app:…" for apps. `store` is its page in the store, if it has to be installed from there.
/// `dati`: whether to put its settings back, if the file has them. `nel_file`: the program is there too, no need to download it.
struct Riga { id: String, nome: String, nota: &'static str, extra: String, dati: Option<bool>, nel_file: bool, si: bool, attiva: bool, store: Option<String> }
pub struct Importo { config: Config, righe: Vec<Riga>, accendi: bool, generali: bool, moduli: Vec<Definizione> } // generali: also RustyHub's own settings
impl Importo {
    pub fn app(&self) -> &BTreeMap<String, AppScelta> { &self.config.app }
    /// Also those added from elsewhere, if the store has them.
    pub fn nello_store(&mut self, c: &Catalogo) {
        for r in self.righe.iter_mut().filter(|r| r.nota == DA_PAGINA) {
            if let Some(v) = r.id.strip_prefix("app:").and_then(|k| self.config.app.get(k)).and_then(|a| c.voci.iter().find(|v| v.stessa(a))) { (r.store, r.nota) = (Some(v.id.clone()), "App: si installa dallo store") }
        }
    }
}
const DA_PAGINA: &str = "App: va scaricata dalla sua pagina";
pub struct Esporto { righe: Vec<Riga>, trovate: Vec<Trovate>, backup: bool, programmi: bool }
/// Starting over: first a confirmation, then whether to export everything before.
#[derive(Clone, Copy, PartialEq)]
pub enum Fresco { No, Confermi, Chiedo }
/// Above this, an app's data isn't just settings: it's taken only if asked.
const TANTO: u64 = 200 << 20;

/// Every mod and app of the file. `ce` says whether an app's program is already on this PC.
fn elenca(c: &Config, moduli: &[Definizione], nome: impl Fn(&Definizione) -> String, ce: impl Fn(&str, &AppScelta) -> bool) -> Vec<Riga> {
    let mut o: Vec<Riga> = moduli.iter().map(|d| Riga { id: d.id.clone(), nome: nome(d), nota: "Mod", extra: String::new(), dati: None, nel_file: false, si: c.moduli.get(&d.id).is_some_and(|m| m.installata), attiva: true, store: None }).collect();
    // exported before 0.5.4, or removed by hand: only its settings are left
    o.extend(c.moduli.iter().filter(|(id, m)| m.installata && moduli.iter().all(|d| d.id != **id)).map(|(id, _)| Riga { id: id.clone(), nome: id.clone(), nota: "Mod: nel file ci sono solo le impostazioni", extra: String::new(), dati: None, nel_file: false, si: false, attiva: false, store: None }));
    o.extend(c.app.iter().map(|(k, a)| {
        let store = Some(&a.notizie.catalogo).and_then(|p| catalog::id_di(p)).map(String::from).filter(|_| !ce(k, a));
        let nota = if ce(k, a) { "App: è già sul PC" } else if store.is_some() { "App: si installa dallo store" } else { DA_PAGINA };
        Riga { id: format!("app:{k}"), nome: a.nome.clone(), nota, extra: String::new(), dati: None, nel_file: false, si: true, attiva: true, store }
    }));
    o
}
/// What was chosen, added to the settings of now, and what to install. `presente`: an app that is already here stays as it is.
fn scegli(i: Importo, mut ora: Config, presente: impl Fn(&str, &AppScelta) -> bool) -> (Config, Vec<String>) {
    let (mut c, mut da_installare) = (i.config, vec![]);
    if i.generali { ora.generali = Generali { avvio_chiesto: ora.generali.avvio_chiesto, ..c.generali } }
    for r in i.righe {
        if let Some(k) = r.id.strip_prefix("app:") {
            if !r.si { continue }
            da_installare.extend(r.store);
            if !ora.app.get(k).is_some_and(|a| presente(k, a)) && let Some(a) = c.app.remove(k) { ora.app.insert(k.into(), a); }
        } else if r.si {
            let mut m = c.moduli.remove(&r.id).unwrap_or_default();
            (m.installata, m.accesa) = (true, i.accendi);
            ora.moduli.insert(r.id, m);
        } else if !r.attiva && !ora.moduli.contains_key(&r.id) && let Some(m) = c.moduli.remove(&r.id) { ora.moduli.insert(r.id, m); } // its settings wait for its folder
    }
    (ora, da_installare)
}

impl Finestra {
    pub(super) fn prepara_importo(&mut self, ctx: &Context, config: Config) {
        let arrivate = self.dati.join(backup::ARRIVATE);
        let mut moduli = definition::trova(&arrivate);
        // the file may have only the settings of a mod that is here
        moduli.extend(self.moduli.iter().filter(|d| config.moduli.contains_key(&d.id) && moduli.iter().all(|x| x.id != d.id)).cloned().collect::<Vec<_>>());
        for d in &moduli { self.prepara_icona(ctx, d.id.clone(), std::fs::read(d.cartella.join(&d.icona)).unwrap_or_default()) }
        let ce = |k: &str, a: &AppScelta| app::programma(&self.dati, k, a).is_file();
        let mut righe = elenca(&config, &moduli, |d| self.tm(d, &d.nome).into(), |k, a| ce(k, a) || self.config.app.get(k).is_some_and(|a| ce(k, a)));
        for r in &mut righe { if r.id.strip_prefix("app:").is_some_and(|k| arrivate.join("app").join(k).is_dir()) { r.dati = Some(true) } }
        for r in &mut righe { r.nel_file = r.nota != "App: è già sul PC" && r.id.strip_prefix("app:").is_some_and(|k| arrivate.join("programmi").join(k).is_dir()) }
        // the catalogue in memory may not be the one the programs match
        if arrivate.join("programmi").join("indice.json").is_file() { (self.vetrina.quando, self.vetrina.catalogo) = (None, None) }
        for (k, a) in &config.app { self.icona_di(ctx, k, a) }
        let manca = righe.iter().any(|r| r.store.is_some() || r.nota == DA_PAGINA); // their icons are in the store
        // on a new PC everything comes; where something is already set up, only if asked
        let generali = self.config.app.is_empty() && self.config.moduli.values().all(|m| !m.installata);
        self.importo = Some(Importo { config, righe, accendi: false, generali, moduli });
        if manca { self.icone_mancanti(ctx); self.carica_negozio(ctx) }
    }
    pub(super) fn domanda_importo(&mut self, ctx: &Context) {
        let Some(mut i) = self.importo.take() else { return };
        let c = self.col;
        let r = Modal::new(Id::unique("importo")).frame(Frame::new().fill(c.tessera).stroke(Stroke::new(1., c.linea)).corner_radius(16).inner_margin(24)).show(ctx, |ui| {
            let z = ctx.content_rect();
            ui.set_width((z.width() - 90.).min(600.));
            self.testa(ui, "Cosa vuoi importare?", &mut i.righe);
            ui.add_space(4.);
            self.sotto(ui, self.t("Quello che hai già resta. Le app che mancano si installano una alla volta."));
            ui.add_space(10.);
            ScrollArea::vertical().max_height((z.height() - 390.).max(120.)).auto_shrink([false, true]).show(ui, |ui| self.strisce(ui, &mut i.righe));
            ui.add_space(6.);
            self.riga(ui, false, self.t("Impostazioni di RustyHub"), self.t("Lingua, tema e scorciatoia, al posto di quelle di adesso"), |ui| if self.sw(ui, i.generali, self.t("Impostazioni di RustyHub")) { i.generali = !i.generali });
            if i.righe.iter().any(|r| r.si && !is_app(&r.id)) {
                self.riga(ui, false, self.t("Accendi subito le mod scelte"), self.t("Sono programmi veri: fallo solo se il file è tuo"), |ui| if self.sw(ui, i.accendi, self.t("Accendi subito le mod scelte")) { i.accendi = !i.accendi });
            }
            if i.righe.iter().any(|r| r.si && r.dati == Some(true)) { self.sotto(ui, self.t("Le impostazioni delle app prendono il posto di quelle che ci sono.")) }
            ui.add_space(8.);
            ui.horizontal(|ui| if ui.add_enabled(self.collegata, self.primo(self.t("Continua"))).clicked() { Some(true) } else if ui.button(self.t("Annulla")).clicked() { Some(false) } else { None }).inner
        });
        match r.inner.or_else(|| ctx.input(|i| i.key_pressed(Key::Escape)).then_some(false)) {
            Some(true) => self.applica_importo(ctx, i),
            Some(false) => { let _ = std::fs::remove_dir_all(self.dati.join(backup::ARRIVATE)); self.viste.clear(); self.rileggi(ctx); self.guarda_app(ctx) } // the icons go back to the current apps
            None => self.importo = Some(i),
        }
    }
    /// The exported file can also carry the apps' own settings: first it looks for them.
    pub(super) fn cerca_impostazioni(&mut self, ctx: &Context, backup: bool) {
        let app = self.config.app.clone();
        self.lavora(ctx, "Cerco le impostazioni delle app…", 0, move |_| { let b = app_data::basi(); Arrivo::Impostazioni(app.iter().filter_map(|(k, a)| app_data::trova(&b, k, a)).collect(), backup) });
    }
    pub(super) fn prepara_esporto(&mut self, ctx: &Context, trovate: Vec<Trovate>, backup: bool) {
        self.da_esportare.clear();
        if self.config.app.is_empty() { return self.scegli_file(ctx, Scelto::Esporta(backup), false, &["zip".into()]) }
        // all of them, so it's clear which ones stay out
        let mut righe: Vec<_> = self.config.app.iter().map(|(k, a)| {
            let peso = trovate.iter().find(|t| t.id == *k).map(|t| t.peso);
            Riga { id: format!("app:{k}"), nome: a.nome.clone(), nota: if peso.is_some() { "" } else { "Nessuna impostazione trovata" }, extra: peso.map_or(String::new(), |p| if p < 1 << 20 { format!("{} KB", p.div_ceil(1024)) } else { mega(p) }), dati: None, nel_file: false, si: peso.is_some_and(|p| p < TANTO), attiva: peso.is_some(), store: None }
        }).collect();
        righe.sort_by_key(|r| !r.attiva);
        self.esporto = Some(Esporto { righe, trovate, backup, programmi: false });
        self.carica_negozio(ctx); // to know how much the programs weigh
    }
    pub(super) fn domanda_esporto(&mut self, ctx: &Context) {
        let Some(mut e) = self.esporto.take() else { return };
        let c = self.col;
        let r = Modal::new(Id::unique("esporto")).frame(Frame::new().fill(c.tessera).stroke(Stroke::new(1., c.linea)).corner_radius(16).inner_margin(24)).show(ctx, |ui| {
            let z = ctx.content_rect();
            ui.set_width((z.width() - 90.).min(600.));
            self.testa(ui, "Di quali app vuoi anche le impostazioni?", &mut e.righe);
            ui.add_space(4.);
            self.sotto(ui, self.t("Possono contenere i tuoi accessi: non dare questo file ad altri."));
            ui.add_space(10.);
            ScrollArea::vertical().max_height((z.height() - 340.).max(120.)).auto_shrink([false, true]).show(ui, |ui| self.strisce(ui, &mut e.righe));
            ui.add_space(6.);
            let loro = self.vetrina.catalogo.as_ref().map(|c| c.loro(&self.config.app).fold((0, 0), |s, x| (s.0 + 1, s.1 + x.1.peso)));
            let nota = self.t("Per installarli senza internet. Ora li riscarica dallo store").to_string() + &loro.map_or(String::new(), |(n, p)| format!(": {n}/{} app, {}", self.config.app.len(), mega(p)));
            self.riga(ui, false, self.t("Anche i programmi"), &nota, |ui| ui.add_enabled_ui(loro.is_some_and(|l| l.0 > 0), |ui| if self.sw(ui, e.programmi, self.t("Anche i programmi")) { e.programmi = !e.programmi }));
            ui.add_space(14.);
            ui.horizontal(|ui| if ui.add(self.primo(self.t("Continua"))).clicked() { Some(true) } else if ui.button(self.t("Annulla")).clicked() { Some(false) } else { None }).inner
        });
        match r.inner.or_else(|| ctx.input(|i| i.key_pressed(Key::Escape)).then_some(false)) {
            Some(true) => {
                self.da_esportare = e.trovate.into_iter().filter(|t| e.righe.iter().any(|r| r.si && r.id.strip_prefix("app:") == Some(t.id.as_str()))).collect();
                self.con_programmi = e.programmi;
                // tests can't use the Windows dialog
                if std::env::var_os("RUSTYHUB_TEST").is_some() && let Some(f) = std::env::var_os("RUSTYHUB_EXPORT") { let _ = self.tx.send(Arrivo::File(Scelto::Esporta(e.backup), f.into())); return ctx.request_repaint() }
                self.scegli_file(ctx, Scelto::Esporta(e.backup), false, &["zip".into()])
            }
            Some(false) => {}
            None => self.esporto = Some(e),
        }
    }
    pub(super) fn domanda_fresco(&mut self, ctx: &Context) {
        let c = self.col;
        let mut togli = self.togli;
        let r = Modal::new(Id::unique("fresco")).frame(Frame::new().fill(c.tessera).stroke(Stroke::new(1., c.linea)).corner_radius(16).inner_margin(24)).show(ctx, |ui| {
            ui.set_width(520.);
            ui.label(RichText::new(self.t("Cosa vuoi togliere?")).font(grasso(18.)));
            ui.add_space(4.);
            self.sotto(ui, self.t("L’elenco delle app si svuota sempre. I programmi installati restano."));
            ui.add_space(8.);
            for (i, (n, d)) in [("Anche le impostazioni di RustyHub", "Lingua, tema, scorciatoia, avvio con Windows"), ("Anche le tue mod", "Con le loro impostazioni")].into_iter().enumerate() {
                self.riga(ui, i == 0, self.t(n), self.t(d), |ui| if self.sw(ui, togli[i], self.t(n)) { togli[i] = !togli[i] });
            }
            ui.add_space(8.);
            self.sotto(ui, self.t("Il backup salva tutto in un file, da importare se cambi idea. Senza, quello che togli resta nel Cestino."));
            ui.add_space(12.);
            ui.horizontal(|ui| {
                let si = ui.add(self.primo(self.t("Esporta e ricomincia"))).clicked();
                let senza = ui.button(self.t("Senza backup")).clicked();
                if ui.button(self.t("Annulla")).clicked() { Some(None) } else if si { Some(Some(true)) } else if senza { Some(Some(false)) } else { None }
            }).inner
        });
        self.togli = togli;
        let Some(r) = r.inner.or_else(|| ctx.input(|i| i.key_pressed(Key::Escape)).then_some(None)) else { return };
        self.fresco = Fresco::No;
        match r { Some(true) => self.cerca_impostazioni(ctx, true), Some(false) => self.ricomincia(), None => {} }
    }
    /// An app downloaded into RustyHub's folder goes away with it: if it's open, its files can't be moved.
    pub(super) fn aperta_in_cartella(&self) -> bool { self.config.app.iter().any(|(k, a)| app::nostra(a) && !app::aperti(&app::prefisso(&self.dati, k, a)).is_empty()) }
    pub(super) fn ricomincia(&mut self) {
        if self.aperta_in_cartella() { self.esito = Some((true, "Un file è in uso: non ho tolto niente. Chiudi le app e riprova.".into())); return }
        (self.chiudo, self.sporco) = (true, false);
        self.esito = Some((false, "Riavvio RustyHub…".into()));
        let [impostazioni, moduli] = self.togli;
        invia(DaFinestra::Ricomincia { impostazioni, moduli });
    }
    /// The title, and on the right the button that selects or clears every row.
    fn testa(&self, ui: &mut Ui, titolo: &str, righe: &mut [Riga]) {
        ui.allocate_ui_with_layout(vec2(ui.available_width(), 30.), Layout::right_to_left(Align::Center), |ui| {
            if righe.iter().any(|r| r.attiva) {
                let tutte = righe.iter().all(|r| r.si || !r.attiva);
                let b = Button::new(RichText::new(self.t(if tutte { "Deseleziona tutto" } else { "Seleziona tutto" })).font(grasso(13.)));
                if ui.add(b).on_hover_cursor(CursorIcon::PointingHand).clicked() { righe.iter_mut().filter(|r| r.attiva).for_each(|r| r.si = !tutte) }
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| ui.add(Label::new(RichText::new(self.t(titolo)).font(grasso(18.))).wrap()));
        });
    }
    fn strisce(&self, ui: &mut Ui, righe: &mut [Riga]) {
        ui.set_max_width(ui.available_width() - 6.);
        ui.spacing_mut().item_spacing.y = 4.;
        for r in righe {
            let z = self.striscia(ui, r);
            if z.gained_focus() { z.scroll_to_me(None) } // from the keyboard
            if z.clicked() { r.si = !r.si }
        }
    }
    /// A thin row: many must fit at once.
    fn striscia(&self, ui: &mut Ui, x: &mut Riga) -> Response {
        let c = self.col;
        let (z, r) = ui.allocate_exact_size(vec2(ui.available_width(), 42.), if x.attiva { Sense::click() } else { Sense::hover() });
        r.widget_info(|| WidgetInfo::selected(Role::CheckBox, x.attiva, x.si, &x.nome));
        let p = ui.painter();
        p.rect(z, 10., c.fondo, Stroke::new(1., if r.has_focus() { c.chiaro } else if x.si { c.principale } else if r.hovered() { c.grigio } else { c.linea }), StrokeKind::Inside);
        self.icona(p, &x.id, Rect::from_center_size(pos2(z.left() + 24., z.center().y), vec2(32., 32.)), x.si);
        let nota = p.layout_no_wrap(if x.nota.is_empty() { x.extra.clone() } else if x.extra.is_empty() { self.t(if x.nel_file { "App: il programma è nel file" } else { x.nota }).into() } else { format!("{}, {}", self.t(x.nota), x.extra) }, mono(12.), c.tenue);
        // its own switch: the app without its settings
        let voce = x.dati.map(|_| p.layout_no_wrap(self.t("Impostazioni").into(), mono(12.), if x.si { c.t } else { c.tenue }));
        let destra = z.right() - 46. - voce.as_ref().map_or(0., |v| v.size().x + 72.);
        let nome = p.layout_job(una_riga(&x.nome, grasso(14.), c.t, destra - z.left() - nota.size().x - 64.));
        p.galley(pos2(z.left() + 50., z.center().y - nome.size().y / 2.), nome, c.t);
        p.galley(pos2(destra - nota.size().x, z.center().y - nota.size().y / 2.), nota, c.tenue);
        self.spunta(p, pos2(z.right() - 22., z.center().y), x.si, x.attiva);
        if let (Some(v), Some(si)) = (voce, &mut x.dati) {
            p.galley(pos2(destra + 18., z.center().y - v.size().y / 2.), v, c.t);
            let mut u = ui.new_child(UiBuilder::new().id_salt(("dati", &x.id)).max_rect(Rect::from_min_max(pos2(z.right() - 90., z.top()), pos2(z.right() - 46., z.bottom()))).layout(Layout::right_to_left(Align::Center)));
            if !x.si { u.disable() }
            if self.sw(&mut u, *si && x.si, &format!("{}: {}", x.nome, self.t("Impostazioni"))) { *si = !*si }
        }
        if x.attiva { r.on_hover_cursor(CursorIcon::PointingHand) } else { r }
    }
    fn applica_importo(&mut self, ctx: &Context, i: Importo) {
        let da = self.dati.join(backup::ARRIVATE);
        // first the files: if one is in use, the settings stay as they are
        for d in i.moduli.iter().filter(|d| d.cartella.starts_with(&da) && i.righe.iter().any(|r| r.si && r.id == d.id)) {
            if let Err(e) = backup::metti_mod(&d.cartella, &self.dati) { let _ = std::fs::remove_dir_all(&da); self.viste.clear(); self.rileggi(ctx); self.guarda_app(ctx); self.esito = Some((true, e)); return }
        }
        let _ = std::fs::remove_dir_all(self.dati.join("programmi")); // from an earlier import
        for k in i.righe.iter().filter(|r| r.si && r.nel_file).filter_map(|r| r.id.strip_prefix("app:")) { backup::metti_programma(&self.dati, k) }
        let accese = i.accendi || !i.righe.iter().any(|r| r.si && !is_app(&r.id));
        let con_dati: BTreeSet<String> = i.righe.iter().filter(|r| r.si && r.dati == Some(true)).filter_map(|r| r.id.strip_prefix("app:")).map(String::from).collect();
        let (c, store) = scegli(i, self.config.clone(), |k, a| app::programma(&self.dati, k, a).is_file());
        self.config = c.clone();
        self.viste.clear();
        self.rileggi(ctx);
        self.guarda_app(ctx);
        self.carica_sfondo(ctx);
        invia(DaFinestra::Importa { config: c });
        self.vai(Pagina::Casa);
        self.app = !store.is_empty();
        let testo = if accese { "Importato." } else { "Importato. Le mod sono spente: accendi quelle di cui ti fidi." };
        self.esito = Some((false, testo.into()));
        self.installa_dallo_store(ctx, store);
        if con_dati.is_empty() { let _ = std::fs::remove_dir_all(&da); return }
        // before the apps are installed: they find them the first time they open
        let (dati, app) = (self.dati.clone(), self.config.app.clone());
        self.lavora(ctx, "Rimetto le impostazioni delle app…", 0, move |_| {
            let (b, prima, mut bene) = (app_data::basi(), dati.join("app-prima"), true);
            // an open app would write its own again when it closes
            for (k, a) in app.iter().filter(|x| con_dati.contains(x.0)) { bene &= app::aperti(&app::prefisso(&dati, k, a)).is_empty() && app_data::ripristina(&b, &da.join("app"), &prima, k, a) }
            let _ = std::fs::remove_dir_all(&da);
            Arrivo::Ripristinate(if bene { Ok(testo.into()) } else { Err("Importato, ma mancano le impostazioni di qualche app aperta. Chiudi le app e importa di nuovo.".into()) })
        });
    }
}

#[cfg(test)]
mod prove {
    use super::*;
    #[test]
    fn tiene_solo_le_scelte() {
        let mut c = Config::default();
        for id in ["barra", "persa"] { c.moduli.entry(id.into()).or_default().installata = true }
        for (k, p) in [("caius", "https://rustyard.store/apps/caius/"), ("mia", ""), ("arke", "https://rustyard.store/apps/arke/"), ("via", "https://rustyard.store/apps/via/")] { c.app.insert(k.into(), AppScelta { notizie: Notizie { catalogo: p.into(), ..Default::default() }, ..Default::default() }); }
        let d = |id: &str| Definizione { id: id.into(), nome: id.into(), descrizione: String::new(), ruolo: String::new(), en: HashMap::new(), it: HashMap::new(), programma: String::new(), icona: String::new(), app: false, richiede: vec![], impostazioni: vec![], cartella: PathBuf::new() };
        let mut righe = elenca(&c, &[d("barra"), d("altra")], |d| d.nome.clone(), |k, _| k == "arke");
        let vedi: Vec<_> = righe.iter().map(|r| (r.id.as_str(), r.si, r.attiva, r.store.is_some())).collect();
        assert_eq!(vedi, [("barra", true, true, false), ("altra", false, true, false), ("persa", false, false, false), ("app:arke", true, true, false), ("app:caius", true, true, true), ("app:mia", true, true, false), ("app:via", true, true, true)]);
        righe.last_mut().unwrap().si = false;
        // what was there stays, and an app that is already here isn't replaced
        let mut ora = Config::default();
        ora.generali.scorciatoia = "mia".into();
        ora.moduli.entry("altra".into()).or_default().accesa = true;
        for k in ["arke", "vecchia"] { ora.app.insert(k.into(), AppScelta { nome: "qui".into(), ..Default::default() }); }
        let (n, store) = scegli(Importo { config: c, righe, accendi: true, generali: false, moduli: vec![] }, ora, |k, _| k == "arke");
        assert_eq!(store, ["caius"]);
        assert_eq!((n.app.keys().map(String::as_str).collect::<Vec<_>>(), n.app["arke"].nome.as_str(), n.generali.scorciatoia.as_str()), (vec!["arke", "caius", "mia", "vecchia"], "qui", "mia"));
        let m = |id: &str| (n.moduli[id].installata, n.moduli[id].accesa);
        assert_eq!([m("barra"), m("altra"), m("persa")], [(true, true), (false, true), (true, false)]); // the lost one comes back with its settings if its folder does
    }
}
