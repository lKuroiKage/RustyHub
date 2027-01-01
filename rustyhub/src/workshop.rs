//! The mods someone is making, the editor to write them in, and what gets dragged onto the window. Part of `window`.
use super::*;
use crate::projects::{self, Progetto};

/// The window that creates a mod.
#[derive(Default)]
pub struct Nuova { nome: String, descrizione: String, icona: Option<projects::Icona>, errore: Option<String> }
/// What to do with a mod's row.
enum Fai { Elimina(String), Cartella(PathBuf), Codice(PathBuf), Prova(PathBuf, String) }

/// A rounded rectangle made of dashes.
pub fn tratteggio(p: &Painter, z: Rect, raggio: f32, s: Stroke, pieno: f32, vuoto: f32) {
    let mut v = vec![];
    for (c, da) in [(pos2(z.right() - raggio, z.top() + raggio), -90f32), (pos2(z.right() - raggio, z.bottom() - raggio), 0.), (pos2(z.left() + raggio, z.bottom() - raggio), 90.), (pos2(z.left() + raggio, z.top() + raggio), 180.)] {
        for i in 0..=8 { v.push(c + raggio * Vec2::angled((da + 90. * i as f32 / 8.).to_radians())) }
    }
    v.push(v[0]);
    p.extend(Shape::dashed_line(&v, s, pieno, vuoto));
}

impl Finestra {
    fn cornice(&self) -> Frame { let c = self.col; Frame::new().fill(c.tessera).stroke(Stroke::new(1., c.linea)).corner_radius(16).inner_margin(24) }
    /// Reads the folder again: whoever is writing a mod changes it outside RustyHub.
    pub fn apri_officina(&mut self, ctx: &Context) { self.progetti = projects::elenco(); self.rileggi(ctx); self.vai(Pagina::Officina) }

    /// The chosen editor, otherwise the suggested one if it's among the apps.
    fn editor(&self) -> Option<PathBuf> {
        let scelto = PathBuf::from(&self.config.generali.editor);
        if scelto.is_file() { return Some(scelto) }
        let (id, a) = self.config.app.iter().find(|(_, a)| [&a.da, &a.notizie.progetto].iter().any(|p| p.eq_ignore_ascii_case(projects::EDITOR)))?;
        Some(app::programma(&self.dati, id, a)).filter(|p| p.is_file())
    }
    fn apri_codice(&mut self, d: PathBuf) {
        match self.editor() {
            Some(e) => if !app::apri_con(&e, &format!("\"{}\"", d.display())) { self.esito = Some((true, "L’editor non si apre. Scegline un altro qui sotto.".into())) },
            None => self.chiedo_editor = Some(d),
        }
    }
    pub fn scegli_editor(&mut self, f: PathBuf) {
        self.config.generali.editor = f.to_string_lossy().into();
        self.sporco = true;
        if let Some(d) = self.chiedo_editor.take() { self.apri_codice(d) }
    }
    fn editor_dallo_store(&mut self, ctx: &Context) { self.chiedo_editor = None; self.carica_negozio(ctx); self.vai(Pagina::Scheda(projects::EDITOR_STORE.into())) }

    pub fn officina(&mut self, ui: &mut Ui) {
        let (mut fai, mut crea, mut scegli, mut guida) = (None, false, false, false);
        let (mut store, mut altro, mut togli, mut strumenti) = (false, false, false, false);
        let libero = self.lavoro.is_none();
        self.pannello(ui, |ui| {
            self.titolo(ui, self.t("Le tue mod"));
            ui.add_space(6.);
            ui.horizontal_wrapped(|ui| {
                crea = ui.add(self.primo(self.t("Crea una mod"))).clicked();
                if !self.moduli.is_empty() { scegli = ui.button(self.t("Scegli quali usare")).clicked() }
            });
            ui.add_space(8.);
            for (i, Progetto { def: d }) in self.progetti.iter().enumerate() {
                let dentro = self.moduli.iter().any(|m| m.id == d.id);
                self.riga(ui, i == 0, &d.nome, self.t(if dentro { "Progetto tuo, già in RustyHub" } else { "Progetto tuo, non ancora in RustyHub" }), |ui| {
                    if ui.add_enabled_ui(libero, |ui| self.simbolo(ui, "cestino", self.t("Elimina la mod"), false).clicked()).inner { fai = Some(Fai::Elimina(d.id.clone())) }
                    if ui.add_enabled(libero, self.secondo(self.t("Prova in RustyHub"))).clicked() { fai = Some(Fai::Prova(d.cartella.clone(), d.id.clone())) }
                    if ui.button(self.t("Modifica il codice")).clicked() { fai = Some(Fai::Codice(d.cartella.clone())) }
                    if ui.button(self.t("Cartella")).clicked() { fai = Some(Fai::Cartella(d.cartella.clone())) }
                });
            }
            let altre: Vec<_> = self.moduli.iter().filter(|m| self.progetti.iter().all(|p| p.def.id != m.id)).collect();
            for (i, d) in altre.iter().enumerate() {
                self.riga(ui, i == 0 && self.progetti.is_empty(), self.tm(d, &d.nome), self.tm(d, &d.descrizione), |ui| {
                    if ui.add_enabled_ui(libero, |ui| self.simbolo(ui, "cestino", self.t("Elimina la mod"), false).clicked()).inner { fai = Some(Fai::Elimina(d.id.clone())) }
                    if ui.button(self.t("Cartella")).clicked() { fai = Some(Fai::Cartella(d.cartella.clone())) }
                });
            }
            if altre.is_empty() && self.progetti.is_empty() { self.sotto(ui, self.t("Ancora nessuna. Creane una, o trascina qui quella che hai già.")) }
        });
        self.novita(ui);
        self.pannello(ui, |ui| {
            self.capitolo(ui, self.t("Per scriverle"));
            let e = self.editor();
            let mio = !self.config.generali.editor.is_empty();
            let nome = e.as_ref().map_or(String::new(), |p| p.display().to_string());
            self.riga(ui, true, self.t("Editor del codice"), if e.is_some() { &nome } else { self.t("Ti consigliamo RSCode: è come Visual Studio Code, rifatto in Rust") }, |ui| {
                if mio { togli = ui.add(rosso(self.t("Rimuovi"))).clicked() }
                altro = ui.button(self.t("Scegli un .exe")).clicked();
                if e.is_none() { store = ui.add(self.secondo(self.t("Scarica RSCode"))).clicked() }
            });
            if let Some(s) = self.strumenti {
                let nota = match s { (true, true) => "Rust e gli strumenti di Microsoft ci sono già", (true, _) => "Rust c’è già, mancano gli strumenti di Microsoft: alcuni GB", _ => "Rust da rust-lang.org, 12 MB, più gli strumenti di Microsoft: alcuni GB" };
                self.riga(ui, false, self.t("Strumenti per creare mod"), self.t(nota), |ui| if s != (true, true) { strumenti = ui.add_enabled(libero, Button::new(self.t("Installa"))).clicked() });
            }
            self.riga(ui, false, self.t("Chiedi al tuo agente"), self.t("Una guida per Claude Code, Codex e simili: la mod la scrive lui"), |ui| guida = ui.button(self.t("Scarica la guida")).clicked());
        });
        let ctx = ui.ctx().clone();
        if crea { self.crea_mod(&ctx) }
        if scegli { self.vai(Pagina::Installa) }
        if guida { self.chiedo_agente = true }
        if store { self.editor_dallo_store(&ctx) }
        if altro { self.scegli_file(&ctx, Scelto::Editor, false, &["exe".into()]) }
        if togli { self.config.generali.editor.clear(); self.sporco = true }
        if strumenti { self.chiedo_strumenti = true }
        match fai {
            Some(Fai::Elimina(id)) => self.elimino = Some(id),
            Some(Fai::Cartella(d)) => apri_cartella(d),
            Some(Fai::Codice(d)) => self.apri_codice(d),
            Some(Fai::Prova(d, id)) => self.prova_mod(&ctx, d, id),
            None => {}
        }
    }
    /// Compiles it and turns it on. The one that was running stays on until the new one is ready.
    fn prova_mod(&mut self, ctx: &Context, d: PathBuf, id: String) {
        if self.strumenti.is_some_and(|s| s != (true, true)) { self.esito = Some((true, "Prima servono gli strumenti per creare mod: installali qui sotto.".into())); return }
        let (dati, accesa) = (self.dati.clone(), self.scelte_di(&id).accesa);
        self.lavora(ctx, "Compilo la mod. La prima volta ci mette di più…", 0, move |_| Arrivo::Provata(projects::compila(&d).and_then(|_| {
            if accesa { invia(DaFinestra::Accendi { id: id.clone(), si: false }) }
            let r = projects::metti(&dati, &d);
            if accesa && r.is_err() { invia(DaFinestra::Accendi { id, si: true }) }
            r
        })));
    }
    /// Before moving a mod to the Recycle Bin: what goes there.
    pub fn domanda_elimina(&mut self, ctx: &Context) {
        let Some(id) = self.elimino.clone() else { return };
        let progetto = self.progetti.iter().find(|p| p.def.id == id).map(|p| &p.def);
        let usata = self.moduli.iter().find(|m| m.id == id);
        let Some(d) = progetto.or(usata) else { self.elimino = None; return };
        let r = Modal::new(Id::unique("elimina mod")).frame(self.cornice()).show(ctx, |ui| {
            ui.set_width((ctx.content_rect().width() - 90.).min(440.));
            ui.add(Label::new(RichText::new(format!("{} {}?", self.t("Vuoi eliminare"), self.tm(d, &d.nome))).font(grasso(18.))).wrap());
            ui.add_space(8.);
            self.sotto(ui, self.t(match (progetto.is_some(), usata.is_some()) { (true, true) => "La mod si spegne ed esce da RustyHub. Nel Cestino va anche la cartella del progetto, col codice.", (true, _) => "La cartella del progetto va nel Cestino, col codice.", _ => "La mod si spegne ed esce da RustyHub. La sua cartella va nel Cestino." }));
            if let Some(p) = progetto { self.piccolo(ui, &p.cartella.display().to_string()) }
            self.sotto(ui, self.t(if usata.is_some() { "Se cambi idea la riprendi da lì, ma le impostazioni scelte in RustyHub si perdono." } else { "Se cambi idea la riprendi da lì." }));
            ui.add_space(12.);
            ui.horizontal(|ui| {
                let si = ui.add_enabled(self.lavoro.is_none() && self.collegata, rosso(self.t("Sposta nel cestino"))).clicked();
                if ui.button(self.t("Annulla")).clicked() { Some(false) } else { si.then_some(true) }
            }).inner
        });
        let Some(si) = r.inner.or_else(|| ctx.input(|i| i.key_pressed(Key::Escape)).then_some(false)) else { return };
        let (p, u) = (progetto.map(|d| d.cartella.clone()), usata.map(|d| d.cartella.clone()));
        self.elimino = None;
        if !si { return }
        let accesa = u.is_some() && self.scelte_di(&id).accesa;
        if accesa { self.accendi(&id, false) }
        self.lavora(ctx, "Sposto nel cestino…", 0, move |_| { let r = projects::cestina(&id, p.as_deref(), u.as_deref()); Arrivo::Eliminata(id, accesa, r) });
    }
    pub fn eliminata(&mut self, ctx: &Context, id: String, accesa: bool, r: Result<(), String>) {
        self.lavoro = None;
        self.progetti = projects::elenco();
        self.rileggi(ctx);
        self.esito = Some(match r {
            Ok(()) => { self.config.moduli.remove(&id); invia(DaFinestra::Elimina { id }); (false, "La mod è nel Cestino.".into()) }
            Err(e) => { if accesa && self.moduli.iter().any(|m| m.id == id) { self.accendi(&id, true) } (true, e) }
        });
    }
    /// A mod whose files are already in place: among the chosen ones, and on.
    pub fn accogli(&mut self, ctx: &Context, id: &str) {
        self.rileggi(ctx);
        let s = self.config.moduli.entry(id.into()).or_default();
        (s.installata, s.accesa) = (true, true);
        self.config.generali.configurato = true;
        invia(DaFinestra::Installa { id: self.config.moduli.iter().filter(|(_, s)| s.installata).map(|(k, _)| k.clone()).collect() });
        invia(DaFinestra::Accendi { id: id.into(), si: true });
    }

    pub fn crea_mod(&mut self, ctx: &Context) { self.nuova = Some(Nuova::default()); self.anteprima(ctx, projects::OROLOGIO.into()) }
    fn anteprima(&mut self, ctx: &Context, dati: Vec<u8>) { self.icone.remove("nuova"); self.prepara_icona(ctx, "nuova".into(), dati) }
    /// The image for the mod being created, picked or dropped.
    pub fn leggi_icona(&self, ctx: &Context, f: PathBuf) {
        let (t, c) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || { let _ = t.send(Arrivo::IconaMod(projects::icona(&f))); c.request_repaint(); });
    }
    pub fn metti_icona(&mut self, ctx: &Context, r: Result<projects::Icona, String>) {
        let Some(n) = &mut self.nuova else { return };
        match r {
            Ok(i) => { let d = i.1.clone(); (n.icona, n.errore) = (Some(i), None); self.anteprima(ctx, d) }
            Err(e) => n.errore = Some(e),
        }
    }
    pub fn domanda_nuova(&mut self, ctx: &Context) {
        let Some(mut n) = self.nuova.take() else { return };
        let (mut scegli, mut togli) = (false, false);
        let r = Modal::new(Id::unique("nuova mod")).frame(self.cornice()).show(ctx, |ui| ScrollArea::vertical().max_height(ctx.content_rect().height() - 80.).min_scrolled_height(ctx.content_rect().height() - 80.).show(ui, |ui| {
            ui.set_width((ctx.content_rect().width() - 90.).min(480.));
            ui.label(RichText::new(self.t("Crea una mod")).font(grasso(18.)));
            ui.add_space(8.);
            self.sotto(ui, self.t("Prepara una cartella con tutto il necessario: una mod che funziona già, un orologio, da trasformare nella tua."));
            ui.add_space(8.);
            ui.label(self.t("Nome"));
            let campo = ui.add(TextEdit::singleline(&mut n.nome).char_limit(40).desired_width(f32::INFINITY).margin(Margin::symmetric(11, 9)));
            if ctx.memory(|m| m.focused().is_none()) { campo.request_focus() }
            ui.label(self.t("Cosa deve fare"));
            ui.add(TextEdit::multiline(&mut n.descrizione).char_limit(2000).desired_rows(3).desired_width(f32::INFINITY).margin(Margin::symmetric(11, 9)));
            ui.add_space(4.);
            ui.horizontal(|ui| {
                let (z, _) = ui.allocate_exact_size(vec2(72., 72.), Sense::hover());
                self.icona(ui.painter(), "nuova", z, true);
                ui.add_space(6.);
                ui.vertical(|ui| {
                    ui.label(self.t("Icona"));
                    ui.add(Label::new(RichText::new(self.t("Meglio con lo sfondo trasparente. Puoi anche trascinarla qui")).size(13.).color(self.col.tenue)).wrap());
                    ui.horizontal_wrapped(|ui| {
                        scegli = ui.button(self.t("Scegli un’immagine")).clicked();
                        if n.icona.is_some() { togli = ui.add(rosso(self.t("Rimuovi"))).clicked() }
                    });
                });
            });
            let id = projects::codice(&n.nome);
            if !id.is_empty() { self.piccolo(ui, &projects::cartella().join(&id).display().to_string()) }
            if let Some(e) = &n.errore { ui.label(RichText::new(self.t(e)).color(ERRORE)); }
            ui.add_space(8.);
            let fatto = ui.horizontal(|ui| {
                let si = ui.add_enabled(!id.is_empty(), self.primo(self.t("Crea il progetto"))).clicked();
                if ui.button(self.t("Annulla")).clicked() { Some(0) } else { si.then_some(1) }
            }).inner;
            ui.add_space(8.);
            let (z, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.), Sense::hover());
            ui.painter().rect_filled(z, 0., self.col.linea);
            ui.add_space(4.);
            self.riga(ui, true, self.t("Oppure falla fare a un’AI"), self.t("Una guida per Claude Code, Codex e simili"), |ui| ui.button(self.t("Scarica la guida")).clicked()).then_some(2).or(fatto)
        }).inner);
        if scegli { self.scegli_file(ctx, Scelto::IconaMod, false, &["svg", "png", "jpg", "jpeg", "webp", "bmp", "ico"].map(String::from)) }
        if togli { n.icona = None; self.anteprima(ctx, projects::OROLOGIO.into()) }
        match r.inner.or_else(|| ctx.input(|i| i.key_pressed(Key::Escape)).then_some(0)) {
            Some(1) => match projects::crea(&self.dati, &n.nome, &n.descrizione, n.icona.clone()) {
                Ok(_) => { self.apri_officina(ctx); self.esito = Some((false, "Mod creata. Scrivi il codice, poi premi Prova in RustyHub.".into())) }
                Err(e) => { n.errore = Some(e); self.nuova = Some(n) }
            },
            Some(2) => self.chiedo_agente = true,
            Some(_) => {}
            None => self.nuova = Some(n),
        }
    }
    pub fn domanda_editor(&mut self, ctx: &Context) {
        let r = Modal::new(Id::unique("editor")).frame(self.cornice()).show(ctx, |ui| {
            ui.set_width((ctx.content_rect().width() - 90.).min(460.));
            ui.label(RichText::new(self.t("Con cosa vuoi scrivere il codice?")).font(grasso(18.)));
            ui.add_space(8.);
            self.sotto(ui, self.t("Ti consigliamo RSCode: è come Visual Studio Code, rifatto in Rust. Lo scarichi dallo store di RustyHub."));
            self.sotto(ui, self.t("Se usi già un altro editor, scegli il suo .exe."));
            ui.add_space(12.);
            ui.horizontal_wrapped(|ui| {
                if ui.add(self.primo(self.t("Scarica RSCode"))).clicked() { return Some(1) }
                if ui.button(self.t("Scegli un .exe")).clicked() { return Some(2) }
                ui.button(self.t("Annulla")).clicked().then_some(0)
            }).inner
        });
        match r.inner.or_else(|| ctx.input(|i| i.key_pressed(Key::Escape)).then_some(0)) {
            Some(1) => self.editor_dallo_store(ctx),
            Some(2) => self.scegli_file(ctx, Scelto::Editor, false, &["exe".into()]), // the window stays: the file picker may be cancelled
            Some(_) => self.chiedo_editor = None,
            None => {}
        }
    }

    /// What gets downloaded to build mods, before doing it.
    pub fn domanda_strumenti(&mut self, ctx: &Context) {
        let r = Modal::new(Id::unique("strumenti")).frame(self.cornice()).show(ctx, |ui| {
            ui.set_width((ctx.content_rect().width() - 90.).min(440.));
            ui.label(RichText::new(self.t("Vuoi scaricare gli strumenti per creare mod?")).font(grasso(18.)));
            ui.add_space(8.);
            self.sotto(ui, self.t("rustup-init.exe, 12 MB, da rust-lang.org: è l’installatore ufficiale di Rust. RustyHub ne controlla l’impronta e lo apre."));
            if self.strumenti.is_some_and(|s| !s.1) { self.sotto(ui, self.t("Ti proporrà lui gli strumenti C++ di Microsoft: servono, e occupano alcuni GB.")) }
            ui.add_space(12.);
            ui.horizontal(|ui| if ui.add(self.primo(self.t("Scarica"))).clicked() { Some(true) } else { ui.button(self.t("Non ora")).clicked().then_some(false) }).inner
        });
        let Some(si) = r.inner.or_else(|| ctx.input(|i| i.key_pressed(Key::Escape)).then_some(false)) else { return };
        self.chiedo_strumenti = false;
        if si { self.installa_strumenti(ctx) }
    }

    /// Looks inside on another thread: a .zip has to be opened.
    pub fn guarda_file(&mut self, ctx: &Context, f: PathBuf) {
        if self.nuova.is_some() { return self.leggi_icona(ctx, f) }
        let (t, c, d) = (self.tx.clone(), ctx.clone(), self.dati.clone());
        std::thread::spawn(move || { let _ = t.send(Arrivo::Trascinata(app::riconosci(&d, &f).map(Box::new))); c.request_repaint(); });
    }
    pub fn mostra_trascinata(&mut self, ctx: &Context, x: app::Trascinata) {
        self.icone.remove("trascinata");
        self.prepara_icona(ctx, "trascinata".into(), x.icona.clone().unwrap_or_default());
        self.trascinata = Some(x);
    }
    pub fn domanda_trascinata(&mut self, ctx: &Context) {
        let Some(x) = &self.trascinata else { return };
        let r = Modal::new(Id::unique("trascinata")).frame(self.cornice()).show(ctx, |ui| {
            ui.set_width((ctx.content_rect().width() - 90.).min(440.));
            let e_mod = x.id.is_some();
            ui.label(RichText::new(self.t(if e_mod { "Vuoi installare questa mod?" } else if x.setup { "Vuoi avviare questo installatore?" } else { "Vuoi aggiungere quest’app?" })).font(grasso(18.)));
            ui.add_space(10.);
            ui.horizontal(|ui| {
                let (z, _) = ui.allocate_exact_size(vec2(84., 84.), Sense::hover());
                self.icona(ui.painter(), "trascinata", z, true);
                ui.add_space(8.);
                ui.vertical(|ui| {
                    ui.add_space(14.);
                    ui.add(Label::new(RichText::new(&x.nome).font(grasso(16.))).truncate());
                    if x.descrizione.is_empty() { self.piccolo(ui, &x.file.file_name().unwrap_or_default().to_string_lossy()) } else { ui.add(Label::new(RichText::new(&x.descrizione).size(13.).color(self.col.tenue)).wrap()); }
                });
            });
            ui.add_space(8.);
            if x.id.as_ref().is_some_and(|i| self.moduli.iter().any(|d| d.id == *i)) { self.sotto(ui, self.t("Ce l’hai già: questa prende il suo posto. Le impostazioni restano.")) }
            self.sotto(ui, self.t("È un programma vero e può fare tutto ciò che puoi fare tu. Aggiungilo solo se ti fidi di chi l’ha fatto."));
            ui.add_space(12.);
            ui.horizontal(|ui| {
                let si = ui.add_enabled(self.lavoro.is_none() && self.collegata, self.primo(self.t(if x.setup { "Avvia" } else if e_mod { "Installa" } else { "Aggiungi" }))).clicked();
                if ui.button(self.t("Annulla")).clicked() { Some(false) } else { si.then_some(true) }
            }).inner
        });
        let Some(si) = r.inner.or_else(|| ctx.input(|i| i.key_pressed(Key::Escape)).then_some(false)) else { return };
        let Some(x) = self.trascinata.take().filter(|_| si) else { return };
        self.vai(Pagina::Aggiungi);
        // the old one has to close before its program can be replaced
        if let Some(id) = x.id.filter(|i| self.scelte_di(i).accesa) { self.accendi(&id, false); self.riaccendi = Some(id) }
        self.confermata = true;
        self.dal_pc(ctx, x.file);
    }
    /// While a file is over the window: where to drop it, and what will happen.
    pub fn bersaglio(&self, ctx: &Context) {
        let sopra = ctx.input(|i| i.raw.hovered_files.first().map(|f| f.path.clone()));
        let prova = std::env::var_os("RUSTYHUB_TEST").is_some() && std::env::var_os("RUSTYHUB_DROP").is_some();
        let k = ctx.animate_bool_with_time(Id::unique("bersaglio"), sopra.is_some() || prova, 0.12);
        if k == 0. { return }
        let (c, z) = (self.col, ctx.content_rect());
        let p = ctx.layer_painter(LayerId::new(Order::Tooltip, Id::unique("bersaglio")));
        p.rect_filled(z, 0., c.fondo.gamma_multiply(0.9 * k));
        let tinta = |x: Color32| x.gamma_multiply(k);
        tratteggio(&p, z.shrink(22.), 22., Stroke::new(2.5, tinta(c.chiaro)), 13., 9.);
        let (o, l) = (z.center() - vec2(0., 46.), (z.height() * 0.11).clamp(30., 62.));
        for d in [vec2(l, 0.), vec2(0., l)] { p.line_segment([o - d, o + d], Stroke::new(9., tinta(c.chiaro))); }
        let logo = self.nuova.is_some();
        let tema = !logo && sopra.flatten().is_some_and(|f| tema_png(&f));
        let g = p.layout(self.t(if logo { "Usa come icona" } else if tema { "Usa questo tema" } else { "Aggiungi una mod o un’app" }).into(), punti(34.), tinta(c.t), z.width() - 90.);
        let sotto = o.y + l + 26.;
        p.galley(pos2(z.center().x - g.size().x / 2., sotto), g.clone(), c.t);
        if !tema { let n = p.layout(self.t(if logo { "Un .svg, .png, .jpg, .webp, .bmp o .ico" } else { "Un .exe, .msi o .zip, oppure la cartella di una mod" }).into(), mono(14.), tinta(c.tenue), z.width() - 90.); p.galley(pos2(z.center().x - n.size().x / 2., sotto + g.size().y + 8.), n, c.t); }
    }
    /// What the guide contains, and where it goes.
    pub fn dentro_la_guida(&self, ui: &mut Ui) {
        let c = self.col;
        Frame::new().fill(c.fondo).stroke(Stroke::new(1., c.linea)).corner_radius(10).inner_margin(14).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 4.;
            ui.horizontal(|ui| {
                ui.label(RichText::new(agent::NOME).font(grasso(13.5)));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| self.piccolo(ui, &format!("{} KB", agent::peso().div_ceil(1024))));
            });
            for t in ["Le istruzioni per l’agente (AGENTS.md)", "Una mod completa da cui partire", "Tutto quello che una mod può fare"] { self.piccolo(ui, &format!("· {}", self.t(t))) }
        });
    }
}
