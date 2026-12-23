//! Boîte de dialogue de l'éditeur d'entreprise.
//!
//! À gauche la liste, à droite l'élément choisi. Le poste choisi sert de
//! pinceau : un clic ou un glisser l'applique aux jours du cycle.

use super::dessin::{couleur, effacer, encre_sur, police, preparer, rect};
use super::{Fenetre, confirmer, message};
use crate::dates::{self, ANNEE_MAX, ANNEE_MIN};
use crate::edition::{CYCLE_MAX, Edition};
use crate::etat::Renommages;
use crate::modele::{Entreprise, position_cycle};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use wxdragon::prelude::*;
use wxdragon::widgets::scrolled_window::ScrollBarConfig;

/// Case d'un jour du cycle, en pixels indépendants de l'écran.
const CASE: (i32, i32) = (46, 40);

struct Editeur {
    ed: RefCell<Edition>,
    poste: Cell<usize>,
    equipe: Cell<usize>,
    /// Vrai pendant une mise à jour par le programme : ignorer les événements.
    muet: Cell<bool>,
    etendue: Cell<i32>,
    resultat: RefCell<Option<(Entreprise, Renommages)>>,

    dialogue: Dialog,
    postes: ListBox,
    code: TextCtrl,
    libelle: TextCtrl,
    teinte: ColourPickerCtrl,
    retirer_poste: Button,
    equipes: ListBox,
    nom_equipe: TextCtrl,
    jours: SpinCtrl,
    retirer_equipe: Button,
    consigne: StaticText,
    cycle: ScrolledWindow,
    repere: StaticText,
    saisie: TextCtrl,
}

/// Ouvre l'éditeur ; renvoie l'entreprise validée, ou `None` si abandon.
pub fn ouvrir(
    parent: &Frame,
    fenetre: &Rc<Fenetre>,
    edition: Edition,
) -> Option<(Entreprise, Renommages)> {
    let d = Dialog::builder(parent, &edition.titre())
        .with_style(
            DialogStyle::DefaultDialogStyle | DialogStyle::ResizeBorder | DialogStyle::MaximizeBox,
        )
        .build();
    let px = |n| d.from_dip_int(n);
    let texte = |t: &str| StaticText::builder(&d).with_label(t).build();
    let bouton = |t: &str| Button::builder(&d).with_label(t).build();
    let champ = |l: i32| TextCtrl::builder(&d).with_size(Size::new(px(l), -1)).build();
    let ligne = || BoxSizer::builder(Orientation::Horizontal).build();
    let cv = SizerFlag::AlignCenterVertical | SizerFlag::Right;
    let bas = SizerFlag::Expand | SizerFlag::Bottom;

    // Identité.
    let nom = champ(280);
    nom.change_value(&edition.contenu.nom);
    let annee = SpinCtrl::builder(&d)
        .with_range(ANNEE_MIN, ANNEE_MAX)
        .with_initial_value(edition.contenu.annee)
        .build();
    annee.set_tooltip("Le cycle de chaque équipe commence le 1er janvier de cette année.");
    let identite = ligne();
    identite.add(&texte("Nom"), 0, cv, px(6));
    identite.add(&nom, 1, cv, px(16));
    identite.add(&texte("Année de référence"), 0, cv, px(6));
    identite.add(&annee, 0, cv, 0);

    // Postes.
    let postes = ListBox::builder(&d).with_size(Size::new(px(210), px(120))).build();
    let (code, libelle) = (champ(60), champ(200));
    code.set_max_length(3);
    let teinte = ColourPickerCtrl::builder(&d).build();
    let ajouter_poste = bouton("Ajouter un poste");
    let retirer_poste = bouton("Supprimer");
    let fiche = FlexGridSizer::builder(0, 2).with_vgap(px(6)).with_hgap(px(8)).build();
    let centre = SizerFlag::AlignCenterVertical;
    fiche.add(&texte("Code"), 0, centre, 0).add(&code, 0, centre, 0);
    fiche.add(&texte("Libellé"), 0, centre, 0).add(&libelle, 0, centre, 0);
    fiche.add(&texte("Couleur"), 0, centre, 0).add(&teinte, 0, centre, 0);
    let boutons = ligne();
    boutons.add(&ajouter_poste, 0, cv, px(6)).add(&retirer_poste, 0, cv, 0);
    let droite = BoxSizer::builder(Orientation::Vertical).build();
    droite.add_sizer(&fiche, 0, bas, px(8)).add_sizer(&boutons, 0, bas, 0);
    let cadre_postes =
        StaticBoxSizerBuilder::new_with_label(Orientation::Horizontal, &d, "Postes").build();
    let bord = SizerFlag::Expand | SizerFlag::All;
    cadre_postes.add(&postes, 0, bord, px(6)).add_sizer(&droite, 1, bord, px(6));

    // Équipes.
    let equipes = ListBox::builder(&d).with_size(Size::new(px(210), px(260))).build();
    let nom_equipe = champ(170);
    let jours = SpinCtrl::builder(&d).with_range(1, CYCLE_MAX as i32).build();
    let (avancer, retarder) = (bouton("−1 jour"), bouton("+1 jour"));
    avancer.set_tooltip("Avance tout le cycle d'un jour");
    retarder.set_tooltip("Retarde tout le cycle d'un jour");
    let ajouter_equipe = bouton("Ajouter une équipe");
    let dupliquer = bouton("Dupliquer avec un retard de");
    let retard =
        SpinCtrl::builder(&d).with_range(0, CYCLE_MAX as i32).with_initial_value(7).build();
    let retirer_equipe = bouton("Supprimer");
    let gestion = ligne();
    gestion.add(&ajouter_equipe, 0, cv, px(6)).add(&dupliquer, 0, cv, px(4));
    gestion.add(&retard, 0, cv, px(4)).add(&texte("jours"), 0, cv, px(12));
    gestion.add(&retirer_equipe, 0, cv, 0);
    let reglage = ligne();
    reglage.add(&texte("Nom"), 0, cv, px(6)).add(&nom_equipe, 1, cv, px(12));
    reglage.add(&texte("Jours du cycle"), 0, cv, px(6)).add(&jours, 0, cv, px(12));
    reglage
        .add(&texte("Décaler"), 0, cv, px(6))
        .add(&avancer, 0, cv, px(4))
        .add(&retarder, 0, cv, 0);
    let consigne = texte("");
    let cycle = ScrolledWindow::builder(&d)
        .with_size(Size::new(px(CASE.0 * 14 + 24), px(CASE.1 * 3 + 6)))
        .with_style(ScrolledWindowStyle::VScroll)
        .build();
    preparer(&cycle);
    let repere = texte("");
    let saisie = champ(400);
    saisie.set_tooltip("Un code par jour, par exemple mmaannrrrr");
    let rapide = ligne();
    rapide.add(&texte("Saisie rapide"), 0, cv, px(6)).add(&saisie, 1, cv, 0);
    let droite = BoxSizer::builder(Orientation::Vertical).build();
    droite.add_sizer(&gestion, 0, bas, px(8)).add_sizer(&reglage, 0, bas, px(8));
    droite.add(&consigne, 0, bas, px(4)).add(&cycle, 1, bas, px(4));
    droite.add(&repere, 0, bas, px(8)).add_sizer(&rapide, 0, bas, 0);
    let cadre_equipes =
        StaticBoxSizerBuilder::new_with_label(Orientation::Horizontal, &d, "Équipes et cycles")
            .build();
    cadre_equipes.add(&equipes, 0, bord, px(6)).add_sizer(&droite, 1, bord, px(6));

    // Validation, dans l'ordre habituel du système.
    let ok = Button::builder(&d).with_id(ID_OK).with_label("Enregistrer").build();
    let annuler = Button::builder(&d).with_id(ID_CANCEL).with_label("Annuler").build();
    ok.set_default();
    let validation = StdDialogButtonSizerBuilder::new().build();
    validation.add_button(&ok);
    validation.add_button(&annuler);
    validation.realize();

    let pile = BoxSizer::builder(Orientation::Vertical).build();
    pile.add_sizer(&identite, 0, bord, px(10));
    pile.add_sizer(
        &cadre_postes,
        0,
        SizerFlag::Expand | SizerFlag::Left | SizerFlag::Right,
        px(10),
    );
    pile.add_sizer(&cadre_equipes, 1, bord, px(10));
    pile.add_sizer(&validation, 0, bord, px(10));
    d.set_sizer_and_fit(pile, true);
    d.set_min_size(d.get_size());
    d.centre();

    let e = Rc::new(Editeur {
        ed: RefCell::new(edition),
        poste: Cell::new(0),
        equipe: Cell::new(0),
        muet: Cell::new(false),
        etendue: Cell::new(-1),
        resultat: RefCell::default(),
        dialogue: d,
        postes,
        code,
        libelle,
        teinte,
        retirer_poste,
        equipes,
        nom_equipe,
        jours,
        retirer_equipe,
        consigne,
        cycle,
        repere,
        saisie,
    });

    /// Fonction de rappel ignorée pendant les mises à jour du programme.
    macro_rules! rappel {
        (|$e:ident| $corps:expr) => {{
            let $e = e.clone();
            move |_| {
                if !$e.muet.get() {
                    $corps;
                }
            }
        }};
    }
    nom.on_text_changed(rappel!(|e| e.ed.borrow_mut().contenu.nom = nom.get_value()));
    annee.on_value_changed(rappel!(|e| {
        e.ed.borrow_mut().contenu.annee = annee.value();
        e.afficher_cycle(true);
    }));
    e.postes.on_selection_changed(rappel!(|e| {
        if let Some(i) = e.postes.get_selection() {
            e.poste.set(i as usize);
            e.afficher_poste();
        }
    }));
    e.code.on_text_changed(rappel!(|e| e.modifier_poste()));
    e.libelle.on_text_changed(rappel!(|e| e.modifier_poste()));
    e.teinte.on_colour_changed(rappel!(|e| e.modifier_poste()));
    ajouter_poste.on_click(rappel!(|e| {
        e.ed.borrow_mut().ajouter_poste();
        let dernier = e.ed.borrow().contenu.postes.len() - 1;
        e.poste.set(dernier);
        e.lister_postes();
        e.code.set_focus();
    }));
    e.retirer_poste.on_click(rappel!(|e| {
        e.ed.borrow_mut().supprimer_poste(e.poste.get());
        e.poste.set(0);
        e.lister_postes();
        e.afficher_cycle(true);
    }));
    e.equipes.on_selection_changed(rappel!(|e| {
        if let Some(i) = e.equipes.get_selection() {
            e.equipe.set(i as usize);
            e.afficher_equipe();
        }
    }));
    e.nom_equipe.on_text_changed(rappel!(|e| {
        let (i, nom) = (e.equipe.get(), e.nom_equipe.get_value());
        if let Some(q) = e.ed.borrow_mut().contenu.equipes.get_mut(i) {
            q.libelle = nom.clone();
        }
        e.equipes.set_string(i as u32, &nom);
    }));
    e.jours.on_value_changed(rappel!(|e| {
        let n = e.jours.value().clamp(1, CYCLE_MAX as i32) as usize;
        let pinceau = e.poste.get();
        e.changer_cycle(|c| c.resize(n, pinceau));
    }));
    avancer.on_click(rappel!(|e| e.changer_cycle(|c| c.rotate_left(1))));
    retarder.on_click(rappel!(|e| e.changer_cycle(|c| c.rotate_right(1))));
    ajouter_equipe.on_click(rappel!(|e| {
        if !e.ed.borrow().contenu.postes.is_empty() {
            let i = e.ed.borrow_mut().ajouter_equipe(e.poste.get());
            e.equipe.set(i);
            e.lister_equipes();
        }
    }));
    dupliquer.on_click(rappel!(|e| {
        if !e.ed.borrow().contenu.equipes.is_empty() {
            let i = e.ed.borrow_mut().dupliquer_equipe(e.equipe.get(), retard.value() as usize);
            e.equipe.set(i);
            e.lister_equipes();
        }
    }));
    e.retirer_equipe.on_click(rappel!(|e| {
        e.ed.borrow_mut().contenu.equipes.remove(e.equipe.get());
        e.equipe.set(e.equipe.get().saturating_sub(1));
        e.lister_equipes();
    }));
    e.saisie.on_text_changed(rappel!(|e| {
        let compris = e.ed.borrow_mut().lire_cycle(e.equipe.get(), &e.saisie.get_value());
        if compris {
            e.afficher_cycle(false);
        } else {
            e.repere.set_label("Saisie rapide : un code ne correspond à aucun poste.");
        }
    }));

    let c = e.clone();
    e.cycle.on_paint(move |_| c.peindre());
    let c = e.clone();
    e.cycle.on_size(move |ev| {
        c.ajuster_defilement();
        c.cycle.refresh(false, None);
        ev.skip(true);
    });
    let peint = Rc::new(Cell::new(false));
    let (c, p) = (e.clone(), peint.clone());
    let clic = move |ev: WindowEventData| {
        p.set(true);
        c.appliquer(&ev);
    };
    e.cycle.on_mouse_left_down(clic.clone());
    e.cycle.on_mouse_left_double_click(clic);
    let (c, p) = (e.clone(), peint.clone());
    e.cycle.on_mouse_motion(move |ev| {
        if p.get() {
            c.appliquer(&ev);
        }
    });
    let p = peint.clone();
    e.cycle.on_mouse_left_up(move |_| p.set(false));
    e.cycle.on_mouse_leave(move |_| peint.set(false));

    let (v, f) = (e.clone(), fenetre.clone());
    ok.on_click(move |ev| {
        ev.event.skip(false);
        let r = v.ed.borrow().valider(&f.etat.borrow());
        match r {
            Ok(r) => {
                *v.resultat.borrow_mut() = Some(r);
                v.dialogue.end_modal(ID_OK);
            }
            Err(texte) => {
                message(
                    &v.dialogue,
                    &texte,
                    MessageDialogStyle::OK | MessageDialogStyle::IconWarning,
                );
            }
        }
    });

    // Échap et la croix de la fenêtre passent aussi par ce bouton.
    let a = e.clone();
    annuler.on_click(move |ev| {
        // Sinon wxWidgets ferme la boîte de lui-même, quelle que soit la réponse.
        ev.event.skip(false);
        let question = "Abandonner les modifications ?\n\nCette entreprise n'est pas enregistrée.";
        if !a.ed.borrow().modifie() || confirmer(&a.dialogue, question, "Abandonner") {
            a.dialogue.end_modal(ID_CANCEL);
        }
    });

    e.lister_postes();
    e.lister_equipes();
    nom.set_focus();
    d.show_modal();
    d.destroy();
    e.resultat.take()
}

impl Editeur {
    /// Exécute une mise à jour sans déclencher les fonctions de rappel.
    fn sans_bruit(&self, action: impl FnOnce()) {
        let avant = self.muet.replace(true);
        action();
        self.muet.set(avant);
    }

    fn nom_poste(&self, i: usize) -> String {
        let ed = self.ed.borrow();
        let p = &ed.contenu.postes[i];
        match (p.code.trim(), p.libelle.trim()) {
            ("", "") => "(nouveau poste)".into(),
            (c, "") => c.into(),
            ("", l) => l.into(),
            (c, l) => format!("{c} : {l}"),
        }
    }

    fn lister_postes(&self) {
        self.sans_bruit(|| {
            self.postes.clear();
            for i in 0..self.ed.borrow().contenu.postes.len() {
                self.postes.append(&self.nom_poste(i));
            }
            if self.postes.get_count() > 0 {
                self.postes.set_selection(self.poste.get() as u32, true);
            }
        });
        self.afficher_poste();
    }

    fn afficher_poste(&self) {
        let i = self.poste.get();
        let poste = self.ed.borrow().contenu.postes.get(i).cloned();
        self.sans_bruit(|| {
            self.code.enable(poste.is_some());
            self.libelle.enable(poste.is_some());
            self.teinte.enable(poste.is_some());
            if let Some(p) = &poste {
                self.code.change_value(&p.code);
                self.libelle.change_value(&p.libelle);
                self.teinte.set_colour(couleur(p.couleur));
            }
        });
        let supprimable = poste.is_some() && !self.ed.borrow().poste_utilise(i);
        self.retirer_poste.enable(supprimable);
        self.afficher_consigne();
    }

    fn afficher_consigne(&self) {
        let i = self.poste.get();
        if i < self.ed.borrow().contenu.postes.len() {
            let nom = self.nom_poste(i);
            self.consigne
                .set_label(&format!("Cliquez ou glissez sur les jours pour y mettre « {nom} »."));
        }
    }

    /// Reporte les champs du poste dans le modèle.
    fn modifier_poste(&self) {
        let i = self.poste.get();
        if let Some(p) = self.ed.borrow_mut().contenu.postes.get_mut(i) {
            p.code = self.code.get_value();
            p.libelle = self.libelle.get_value();
            let c = self.teinte.get_colour();
            p.couleur = u32::from_be_bytes([0xFF, c.r, c.g, c.b]);
        }
        self.sans_bruit(|| {
            self.postes.set_string(i as u32, &self.nom_poste(i));
            self.postes.set_selection(i as u32, true);
        });
        self.afficher_consigne();
        self.afficher_cycle(true);
    }

    fn lister_equipes(&self) {
        self.sans_bruit(|| {
            self.equipes.clear();
            for q in &self.ed.borrow().contenu.equipes {
                self.equipes.append(&q.libelle);
            }
            if self.equipes.get_count() > 0 {
                self.equipes.set_selection(self.equipe.get() as u32, true);
            }
        });
        self.afficher_equipe();
    }

    fn afficher_equipe(&self) {
        let nb = self.ed.borrow().contenu.equipes.len();
        self.retirer_equipe.enable(nb > 1);
        let nom =
            self.ed.borrow().contenu.equipes.get(self.equipe.get()).map(|q| q.libelle.clone());
        self.sans_bruit(|| self.nom_equipe.change_value(&nom.unwrap_or_default()));
        self.afficher_cycle(true);
    }

    fn changer_cycle(&self, action: impl FnOnce(&mut Vec<usize>)) {
        if let Some(q) = self.ed.borrow_mut().contenu.equipes.get_mut(self.equipe.get()) {
            action(&mut q.cycle);
        }
        self.afficher_cycle(true);
    }

    /// `texte` : actualiser aussi la saisie rapide (pas pendant qu'on y tape).
    fn afficher_cycle(&self, texte: bool) {
        let ed = self.ed.borrow();
        let i = self.equipe.get();
        let Some(q) = ed.contenu.equipes.get(i) else { return };
        let auj = dates::aujourdhui();
        let ici = position_cycle(ed.contenu.annee, q.cycle.len(), auj);
        let poste = &ed.contenu.postes[q.cycle[ici]];
        self.sans_bruit(|| {
            self.jours.set_value(q.cycle.len() as i32);
            let t = ed.texte_cycle(i);
            self.saisie.enable(t.is_some());
            if texte {
                self.saisie.change_value(&t.unwrap_or_default());
            }
        });
        self.repere.set_label(&format!(
            "Encadré : aujourd'hui ({}), jour {} du cycle, {}.",
            dates::date_cellule(auj),
            ici + 1,
            if poste.libelle.is_empty() { &poste.code } else { &poste.libelle }
        ));
        let supprimable = !ed.poste_utilise(self.poste.get());
        self.retirer_poste.enable(supprimable && self.poste.get() < ed.contenu.postes.len());
        drop(ed);
        self.ajuster_defilement();
        self.cycle.refresh(false, None);
    }

    /// Jours par ligne : un nombre entier de semaines.
    fn colonnes(&self) -> i32 {
        let l = self.cycle.get_client_size().width / self.cycle.from_dip_int(CASE.0);
        (l / 7).clamp(1, 5) * 7
    }

    fn ajuster_defilement(&self) {
        let ed = self.ed.borrow();
        let Some(q) = ed.contenu.equipes.get(self.equipe.get()) else { return };
        let lignes = (q.cycle.len() as i32 + self.colonnes() - 1) / self.colonnes();
        let pas = self.cycle.from_dip_int(CASE.1);
        if lignes != self.etendue.replace(lignes) {
            self.cycle.set_scrollbars(ScrollBarConfig {
                pixels_per_unit_x: 0,
                pixels_per_unit_y: pas,
                no_units_x: 0,
                no_units_y: lignes,
                x_pos: 0,
                y_pos: self.cycle.get_view_start().1,
                no_refresh: true,
            });
        }
    }

    fn case(&self, n: i32) -> Rect {
        let (l, h) = (self.cycle.from_dip_int(CASE.0), self.cycle.from_dip_int(CASE.1));
        let c = self.colonnes();
        let haut = self.cycle.get_view_start().1 * h;
        rect((n % c) * l + 1, (n / c) * h - haut + 1, l - 2, h - 2)
    }

    /// Met le poste choisi sur le jour pointé.
    fn appliquer(&self, ev: &WindowEventData) {
        let p = match ev {
            WindowEventData::MouseButton(b) => b.get_position(),
            WindowEventData::MouseMotion(m) => m.get_position(),
            _ => None,
        };
        let Some(p) = p else { return };
        let i = self.equipe.get();
        let nb = self.ed.borrow().contenu.equipes.get(i).map_or(0, |q| q.cycle.len());
        let dedans =
            |r: Rect| (r.x..r.x + r.width).contains(&p.x) && (r.y..r.y + r.height).contains(&p.y);
        let Some(n) = (0..nb).find(|&n| dedans(self.case(n as i32))) else { return };
        let pinceau = self.poste.get();
        if self.ed.borrow().contenu.equipes[i].cycle[n] != pinceau {
            self.changer_cycle(|c| c[n] = pinceau);
        }
    }

    fn peindre(&self) {
        let dc = AutoBufferedPaintDC::new(&self.cycle);
        effacer(&dc);
        dc.set_background_mode(BackgroundMode::Transparent);
        let ed = self.ed.borrow();
        let Some(q) = ed.contenu.equipes.get(self.equipe.get()) else { return };
        let n = q.cycle.len();
        let ici = position_cycle(ed.contenu.annee, n, dates::aujourdhui());
        let premier = dates::date(ed.contenu.annee, 1, 1);
        let modele = self.case(0);
        let petit = police(&dc, "mer 366", modele.width - 2, modele.height * 45 / 100, false);
        let gras = police(&dc, "mm", modele.width - 6, modele.height * 58 / 100, true);
        let trait_ = Colour::new(0xA8, 0xA8, 0xA8, 255);
        let choix = SystemSettings::get_colour(SystemColour::Highlight);
        for (i, &c) in q.cycle.iter().enumerate() {
            let p = &ed.contenu.postes[c];
            let r = self.case(i as i32);
            let encre = encre_sur(p.couleur);
            let (bord, epaisseur) = if i == ici { (choix, 3) } else { (trait_, 1) };
            dc.set_pen(bord, epaisseur, PenStyle::Solid);
            dc.set_brush(couleur(p.couleur), BrushStyle::Solid);
            dc.draw_rectangle(r.x, r.y, r.width, r.height);
            // Le jour de semaine n'a de sens que si le cycle fait des semaines entières.
            let repere = if n % 7 == 0 {
                let j = dates::indice_semaine(premier + chrono::Days::new(i as u64));
                format!("{} {}", dates::JOURS[j], i + 1)
            } else {
                (i + 1).to_string()
            };
            dc.set_text_foreground(encre);
            dc.set_font(&petit);
            let (l, h) = dc.get_text_extent(&repere);
            dc.draw_text(&repere, r.x + (r.width - l) / 2, r.y + 1);
            dc.set_font(&gras);
            let (l, hc) = dc.get_text_extent(&p.code);
            dc.draw_text(&p.code, r.x + (r.width - l) / 2, r.y + h + (r.height - h - hc) / 2);
        }
    }
}
