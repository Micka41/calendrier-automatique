//! Interface graphique en contrôles natifs : GTK sous Linux, Win32 sous Windows.
//!
//! `Fenetre` regroupe l'état et les contrôles. Les emprunts des `RefCell` sont
//! courts : jamais pendant une boîte de dialogue, qui relance la boucle
//! d'événements et peut rappeler ces mêmes fonctions.

mod dessin;
mod editeur;

use crate::calxml;
use crate::dates::{self, ANNEE_MAX, ANNEE_MIN, MOIS};
use crate::edition::Edition;
use crate::etat::{Etat, Renommages};
use crate::export::{self, Format, Orientation as MiseEnPage};
use crate::maj;
use crate::modele::{Entreprise, Travail};
use crate::stockage::{Stockage, Vue, ecrire_fichier, nom_sur};
use crate::vacances::{self, Periode};
use chrono::{Datelike, Days, Months, NaiveDate};
use dessin::{Ecran, Page, Plan, rect};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use wxdragon::event::window_events::KeyboardEvent;
use wxdragon::prelude::*;
use wxdragon::widgets::button::ButtonBitmapPosition;
use wxdragon::widgets::scrolled_window::ScrollBarConfig;

// Commandes des menus.
const IMPORTER: Id = ID_HIGHEST + 1;
const EXPORTER_CAL: Id = ID_HIGHEST + 2;
const PDF: Id = ID_HIGHEST + 3;
const EXCEL: Id = ID_HIGHEST + 4;
const HTML: Id = ID_HIGHEST + 5;
const IMPRIMER: Id = ID_HIGHEST + 6;
const NOUVELLE: Id = ID_HIGHEST + 7;
const MODIFIER: Id = ID_HIGHEST + 8;
const SUPPRIMER: Id = ID_HIGHEST + 9;
const RESTAURER: Id = ID_HIGHEST + 10;
const EN_LIGNE: Id = ID_HIGHEST + 11;
const DEUX_RANGS: Id = ID_HIGHEST + 12;
const VUE_MOIS: Id = ID_HIGHEST + 13;
const TITRE_ANNEE: Id = ID_HIGHEST + 14;
const PANNEAU: Id = ID_HIGHEST + 15;
const ACTUALISER: Id = ID_HIGHEST + 16;
const DOSSIER: Id = ID_HIGHEST + 17;
const RACCOURCIS: Id = ID_HIGHEST + 18;
const PORTRAIT: Id = ID_HIGHEST + 19;
const OUVRIR: Id = ID_HIGHEST + 20;
const MAJ: Id = ID_HIGHEST + 21;
const MAJ_AUTO: Id = ID_HIGHEST + 22;
const TELECHARGER: Id = ID_HIGHEST + 23;
const FERMER: Id = ID_HIGHEST + 24;
const AGENDA: Id = ID_HIGHEST + 25;

/// `wxWANTS_CHARS` : le contrôle reçoit aussi les flèches et Entrée.
const TOUTES_TOUCHES: i64 = 0x0004_0000;

const TITRE: &str = "Calendrier Automatique";
const AIDE_SELECTION: &str = "Cliquez sur un jour pour changer son poste. Glissez, ou utilisez Maj \
                              et Ctrl, pour en choisir plusieurs.";

thread_local! {
    /// Fenêtre principale, pour les tâches de fond qui reviennent sur ce fil.
    static FENETRE: RefCell<Option<Rc<Fenetre>>> = const { RefCell::new(None) };
}

pub fn lancer() -> Result<(), String> {
    wxdragon::main(|_| match Stockage::ouvrir().and_then(Etat::charger) {
        Ok(etat) => Fenetre::ouvrir(etat),
        Err(e) => {
            let f = Frame::builder().with_title(TITRE).build();
            message(&f, &e, MessageDialogStyle::OK | MessageDialogStyle::IconError);
            f.close(true);
        }
    })
    .map_err(|e| format!("impossible d'ouvrir la fenêtre : {e}"))
}

fn message(parent: &dyn WxWidget, texte: &str, style: MessageDialogStyle) -> i32 {
    MessageDialog::builder(parent, texte, TITRE).with_style(style).build().show_modal()
}

/// Question fermée ; `action` nomme le bouton qui confirme. OK/Annuler plutôt
/// que Oui/Non : ces derniers n'acceptent pas Échap sous Windows.
fn confirmer(parent: &dyn WxWidget, question: &str, action: &str) -> bool {
    let style = MessageDialogStyle::OK
        | MessageDialogStyle::Cancel
        | MessageDialogStyle::CancelDefault
        | MessageDialogStyle::IconQuestion;
    let d = MessageDialog::builder(parent, question, TITRE).with_style(style).build();
    d.set_ok_cancel_labels(action, "Annuler");
    d.show_modal() == ID_OK
}

/// Sélection et navigation.
struct Navigation {
    mois: u32,
    selection: BTreeSet<NaiveDate>,
    /// Point fixe des sélections étendues, et dernier jour atteint.
    ancre: Option<NaiveDate>,
    curseur: Option<NaiveDate>,
    /// Sélection à compléter pendant un glisser avec Ctrl.
    base: BTreeSet<NaiveDate>,
    /// Bouton enfoncé : jour d'origine, et si le pointeur l'a quitté.
    glisser: Option<(NaiveDate, bool)>,
    survol: Option<NaiveDate>,
}

impl Navigation {
    fn vider(&mut self) {
        self.selection.clear();
        self.base.clear();
        self.ancre = None;
        self.curseur = None;
    }

    fn choisir(&mut self, d: NaiveDate) {
        self.vider();
        self.selection.insert(d);
        self.ancre = Some(d);
        self.curseur = Some(d);
        self.mois = d.month();
    }

    /// Sélectionne de l'ancre à `d`, en gardant `base` si demandé.
    fn etendre(&mut self, d: NaiveDate, garder: bool) {
        let a = *self.ancre.get_or_insert(d);
        self.selection = if garder { self.base.clone() } else { BTreeSet::new() };
        self.selection.extend(a.min(d).iter_days().take_while(|x| *x <= a.max(d)));
        self.curseur = Some(d);
    }
}

/// Liste déroulante qui ne se remplit que si son contenu change.
struct Liste {
    controle: Choice,
    contenu: RefCell<Vec<String>>,
}

impl Liste {
    fn nouvelle(parent: &Panel, largeur: i32) -> Self {
        let taille = Size::new(parent.from_dip_int(largeur), -1);
        let controle = Choice::builder(parent).with_size(taille).build();
        Self { controle, contenu: RefCell::default() }
    }

    fn afficher(&self, choix: Vec<String>, actuel: &str) {
        if *self.contenu.borrow() != choix {
            self.controle.clear();
            choix.iter().for_each(|c| self.controle.append(c));
            *self.contenu.borrow_mut() = choix;
        }
        if let Some(i) = self.contenu.borrow().iter().position(|c| c == actuel) {
            self.controle.set_selection(i as u32);
        }
    }

    fn valeur(&self) -> Option<String> {
        self.contenu.borrow().get(self.controle.get_selection()? as usize).cloned()
    }
}

/// Un poste du panneau latéral : bouton d'affectation et nombre de jours.
struct LignePoste {
    travail: Travail,
    bouton: Button,
    nombre: StaticText,
}

pub struct Fenetre {
    pub etat: RefCell<Etat>,
    nav: RefCell<Navigation>,
    plan: RefCell<Plan>,
    /// Taille et défilement appliqués au calendrier.
    etendue: Cell<(i32, i32)>,
    telechargement: Cell<bool>,
    /// Téléchargements déjà tentés pendant cette session.
    tentes: RefCell<HashSet<(String, i32)>>,
    fichier: RefCell<Option<PathBuf>>,

    cadre: Frame,
    menus: Option<MenuBar>,
    avis: InfoBar,
    precedent: Button,
    suivant: Button,
    mois: Liste,
    annee: SpinCtrl,
    entreprise: Liste,
    equipe: Liste,
    pays: Liste,
    vacances: CheckBox,
    zone: Liste,
    calendrier: ScrolledWindow,
    lateral: Panel,
    postes: Panel,
    lignes: RefCell<Vec<LignePoste>>,
    titre: StaticText,
    details: StaticText,
    retablir: Button,
    statut: StatusBar,
}

impl Fenetre {
    // ------------------------------------------------------- Construction

    fn ouvrir(etat: Etat) {
        let cadre = Frame::builder().with_title(TITRE).build();
        cadre.set_size(cadre.from_dip(Size::new(1320, 840)));
        cadre.set_min_size(cadre.from_dip(Size::new(720, 480)));
        if let Some(b) = icone() {
            cadre.set_icon(&b);
        }
        cadre.set_menu_bar(menus());
        let statut = StatusBar::builder(&cadre).with_fields_count(2).build();
        statut.set_status_widths(&[-3, -2]);

        let fond = Panel::builder(&cadre).build();
        let px = |n| fond.from_dip_int(n);
        let avis = InfoBar::builder(&fond).build();

        // Barre de choix.
        // Directement dans `fond` : sinon la barre ne passe pas à la ligne quand la
        // fenêtre rétrécit.
        let barre = fond;
        let precedent = petit_bouton(&barre, "‹");
        let mois = Liste::nouvelle(&barre, 115);
        let annee = SpinCtrl::builder(&barre)
            .with_range(ANNEE_MIN, ANNEE_MAX)
            .with_initial_value(etat.annee())
            .build();
        let suivant = petit_bouton(&barre, "›");
        precedent.set_tooltip("Mois précédent");
        suivant.set_tooltip("Mois suivant");
        let aujourdhui = Button::builder(&barre).with_label("Aujourd'hui").build();
        let entreprise = Liste::nouvelle(&barre, 190);
        let equipe = Liste::nouvelle(&barre, 125);
        let pays = Liste::nouvelle(&barre, 110);
        let vacances = CheckBox::builder(&barre).with_label("Vacances scolaires").build();
        let zone = Liste::nouvelle(&barre, 90);
        let ligne = WrapSizer::builder(Orientation::Horizontal)
            .with_flags(WrapSizerFlag::RemoveLeadingSpaces)
            .build();
        let centre = SizerFlag::AlignCenterVertical | SizerFlag::All;
        // Étiquette et liste vont ensemble à la ligne.
        let champ = |texte: &str, liste: &Liste| {
            let paire = BoxSizer::builder(Orientation::Horizontal).build();
            let t = StaticText::builder(&barre).with_label(texte).build();
            paire.add(&t, 0, SizerFlag::AlignCenterVertical | SizerFlag::Right, px(6));
            paire.add(&liste.controle, 0, SizerFlag::AlignCenterVertical, 0);
            ligne.add_sizer(&paire, 0, centre, px(3));
            ligne.add_spacer(px(5));
        };
        ligne.add(&precedent, 0, centre, px(3));
        ligne.add(&mois.controle, 0, centre, px(3));
        ligne.add(&annee, 0, centre, px(3));
        ligne.add(&suivant, 0, centre, px(3));
        ligne.add(&aujourdhui, 0, centre, px(3)).add_spacer(px(8));
        champ("Entreprise", &entreprise);
        champ("Équipe", &equipe);
        champ("Pays", &pays);
        ligne.add(&vacances, 0, centre, px(5));
        ligne.add(&zone.controle, 0, centre, px(3));

        // Calendrier.
        let calendrier = ScrolledWindow::builder(&fond)
            .with_style(ScrolledWindowStyle::HScroll | ScrolledWindowStyle::VScroll)
            .build();
        calendrier.set_style_raw(calendrier.get_style_raw() | TOUTES_TOUCHES);
        dessin::preparer(&calendrier);

        // Panneau latéral.
        let lateral = Panel::builder(&fond).build();
        lateral.set_min_size(Size::new(px(250), -1));
        let titre = StaticText::builder(&lateral).with_label("").build();
        if let Some(mut f) = titre.get_font() {
            f.set_weight(FontWeight::Bold);
            f.set_point_size(f.get_point_size() + 2);
            titre.set_font(&f);
        }
        let details = StaticText::builder(&lateral).with_label("").build();
        let postes = Panel::builder(&lateral).build();
        postes.set_sizer(
            FlexGridSizer::builder(0, 2).with_vgap(px(4)).with_hgap(px(8)).build(),
            true,
        );
        let retablir = Button::builder(&lateral).with_label("Rétablir le cycle").build();
        retablir.set_tooltip("Touche Suppr");
        let pile = BoxSizer::builder(Orientation::Vertical).build();
        let tout = SizerFlag::Expand | SizerFlag::Left | SizerFlag::Right | SizerFlag::Top;
        pile.add(&titre, 0, tout, px(10));
        pile.add(&postes, 0, tout, px(10));
        pile.add(&retablir, 0, tout, px(10));
        pile.add(&details, 0, tout, px(10));
        lateral.set_sizer(pile, true);

        let milieu = BoxSizer::builder(Orientation::Horizontal).build();
        milieu.add(&calendrier, 1, SizerFlag::Expand | SizerFlag::All, px(6));
        milieu.add(&lateral, 0, SizerFlag::Expand, 0);
        let pile = BoxSizer::builder(Orientation::Vertical).build();
        pile.add(&avis, 0, SizerFlag::Expand, 0);
        pile.add_sizer(&ligne, 0, SizerFlag::Expand | SizerFlag::All, px(4));
        pile.add_sizer(&milieu, 1, SizerFlag::Expand, 0);
        fond.set_sizer(pile, true);

        let noms: Vec<String> = MOIS.iter().map(|m| (*m).to_owned()).collect();
        mois.afficher(noms, "");
        let nav = Navigation {
            mois: dates::aujourdhui().month(),
            selection: BTreeSet::new(),
            ancre: None,
            curseur: None,
            base: BTreeSet::new(),
            glisser: None,
            survol: None,
        };
        let f = Rc::new(Self {
            etat: RefCell::new(etat),
            nav: RefCell::new(nav),
            plan: RefCell::default(),
            etendue: Cell::default(),
            telechargement: Cell::new(false),
            tentes: RefCell::default(),
            fichier: RefCell::default(),
            menus: cadre.get_menu_bar(),
            cadre,
            avis,
            precedent,
            suivant,
            mois,
            annee,
            entreprise,
            equipe,
            pays,
            vacances,
            zone,
            calendrier,
            lateral,
            postes,
            lignes: RefCell::default(),
            titre,
            details,
            retablir,
            statut,
        });
        f.brancher(&aujourdhui);
        FENETRE.with(|x| *x.borrow_mut() = Some(f.clone()));
        f.actualiser();
        cadre.centre();
        cadre.show(true);
        // Windows a reçu l'année alors que le champ n'avait pas encore de largeur, et
        // l'affiche décalée hors du champ : la redonner maintenant qu'il est en place.
        let an = f.annee.value();
        f.annee.set_value(an - 1);
        f.annee.set_value(an);
        calendrier.set_focus();
        f.telecharger_vacances(false);
        if f.etat.borrow().reglages.maj {
            f.chercher_maj(false);
        }
    }

    fn brancher(self: &Rc<Self>, aujourdhui: &Button) {
        /// Clone le `Rc` pour une fonction de rappel.
        macro_rules! rappel {
            (|$f:ident $(, $e:ident)?| $corps:expr) => {{
                let $f = self.clone();
                move |_e| { $(let $e = _e;)? $corps }
            }};
        }
        self.cadre.on_menu(rappel!(|f, e| f.commande(e.get_id())));
        self.avis.on_button(rappel!(|f, e| {
            if e.get_id() == OUVRIR {
                let fichier = f.fichier.borrow().clone();
                if let Some(c) = fichier {
                    f.verifier(open::that_detached(c).map_err(|e| e.to_string()));
                }
                f.avis.dismiss();
            } else if e.get_id() == TELECHARGER {
                f.verifier(open::that_detached(maj::PAGE).map_err(|e| e.to_string()));
                f.avis.dismiss();
            } else {
                // Traitement par défaut : fermer le bandeau.
                e.skip(true);
            }
        }));
        self.precedent.on_click(rappel!(|f| f.avancer(-1)));
        self.suivant.on_click(rappel!(|f| f.avancer(1)));
        aujourdhui.on_click(rappel!(|f| f.aller_au(dates::aujourdhui())));
        self.annee.on_value_changed(rappel!(|f| f.changer_annee(f.annee.value())));
        self.mois.controle.on_selection_changed(rappel!(|f| {
            if let Some(m) = f.mois.controle.get_selection() {
                f.nav.borrow_mut().mois = m + 1;
                f.actualiser();
            }
        }));
        for (liste, champ) in [
            (&self.entreprise, (|e| &mut e.reglages.entreprise) as fn(&mut Etat) -> &mut String),
            (&self.equipe, |e| &mut e.reglages.equipe),
            (&self.pays, |e| &mut e.reglages.pays),
            (&self.zone, |e| &mut e.reglages.zone),
        ] {
            let f = self.clone();
            let id = liste.controle.get_id();
            liste.controle.on_selection_changed(move |_| {
                let listes = [&f.entreprise, &f.equipe, &f.pays, &f.zone];
                let l = listes.into_iter().find(|l| l.controle.get_id() == id);
                if let Some(v) = l.and_then(Liste::valeur) {
                    *champ(&mut f.etat.borrow_mut()) = v;
                    f.choix_modifies();
                }
            });
        }
        self.vacances.on_toggled(rappel!(|f| {
            f.etat.borrow_mut().reglages.vacances = f.vacances.is_checked();
            f.choix_modifies();
        }));
        self.retablir.on_click(rappel!(|f| f.affecter(None)));

        let c = &self.calendrier;
        c.on_paint(rappel!(|f| f.peindre()));
        c.on_size(rappel!(|f, e| {
            f.ajuster_defilement();
            f.calendrier.refresh(false, None);
            e.skip(true);
        }));
        c.on_mouse_left_down(rappel!(|f, e| f.souris(&e, Souris::Enfonce)));
        // Au second clic d'un double-clic, seul cet événement arrive.
        c.on_mouse_left_double_click(rappel!(|f, e| f.souris(&e, Souris::Enfonce)));
        c.on_mouse_motion(rappel!(|f, e| f.souris(&e, Souris::Deplace)));
        c.on_mouse_left_up(rappel!(|f, e| f.souris(&e, Souris::Relache)));
        c.on_key_down(rappel!(|f, e| {
            let traite = matches!(&e, WindowEventData::Keyboard(k) if f.touche(k));
            e.skip(!traite);
        }));
        c.on_char(rappel!(|f, e| {
            let traite = matches!(&e, WindowEventData::Keyboard(k) if f.lettre(k));
            e.skip(!traite);
        }));
        let f = self.clone();
        FileDropTarget::builder(c)
            .with_on_drop_files(move |fichiers, _, _| {
                if let Some(chemin) = fichiers.first() {
                    f.importer(Path::new(chemin));
                }
                true
            })
            .build();
    }

    // ---------------------------------------------------------- Messages

    fn informer(&self, texte: &str) {
        self.statut.set_status_text(texte, 0);
    }

    fn verifier(&self, r: Result<(), String>) {
        if let Err(e) = r {
            message(&self.cadre, &e, MessageDialogStyle::OK | MessageDialogStyle::IconError);
        }
    }

    // --------------------------------------------------------- Affichage

    /// Met tous les contrôles en accord avec l'état.
    fn actualiser(&self) {
        let etat = self.etat.borrow();
        let r = &etat.reglages;
        let noms = |l: Vec<&String>| l.into_iter().cloned().collect::<Vec<_>>();
        self.entreprise
            .afficher(noms(etat.entreprises.iter().map(|e| &e.nom).collect()), &r.entreprise);
        let equipes = etat
            .entreprise()
            .map_or(Vec::new(), |e| e.equipes.iter().map(|q| q.libelle.clone()).collect());
        self.equipe.afficher(equipes, &r.equipe);
        self.pays.afficher(noms(etat.pays.iter().map(|p| &p.nom).collect()), &r.pays);
        let zones = etat.pays_choisi().map_or(Vec::new(), |p| p.zones.clone());
        let a_zones = !zones.is_empty();
        self.zone.afficher(zones, &r.zone);
        self.zone.controle.enable(a_zones && r.vacances);
        self.vacances.set_value(r.vacances);
        self.vacances.enable(a_zones);
        if self.annee.value() != etat.annee() {
            self.annee.set_value(etat.annee());
        }

        let par_mois = r.vue == Vue::Mois;
        let mois = self.nav.borrow().mois;
        self.mois.controle.set_selection(mois - 1);
        self.mois.controle.show(par_mois);
        // En vue annuelle, le champ de l'année a déjà ses propres boutons.
        self.precedent.show(par_mois);
        self.suivant.show(par_mois);

        if let Some(m) = &self.menus {
            let id = match r.vue {
                Vue::EnLigne => EN_LIGNE,
                Vue::DeuxRangs => DEUX_RANGS,
                Vue::Mois => VUE_MOIS,
            };
            m.check_item(id, true);
            m.check_item(TITRE_ANNEE, r.titre_annee);
            m.check_item(PANNEAU, r.panneau);
            m.check_item(MAJ_AUTO, r.maj);
            let une = etat.entreprise().is_some();
            for id in [EXPORTER_CAL, PDF, EXCEL, HTML, AGENDA, IMPRIMER, MODIFIER, SUPPRIMER] {
                m.enable_item(id, une);
            }
            m.enable_item(ACTUALISER, etat.zone_active().is_some());
        }
        self.lateral.show(r.panneau);
        drop(etat);
        self.actualiser_postes();
        self.actualiser_panneau();
        self.actualiser_statut();
        if let Some(p) = self.calendrier.get_parent() {
            p.layout();
            // Windows laisse sinon des traces des contrôles qui se déplacent.
            p.refresh(true, None);
        }
        self.nav.borrow_mut().survol = None;
        self.ajuster_defilement();
        self.calendrier.refresh(false, None);
    }

    /// Recrée les boutons des postes quand ceux-ci ont changé.
    fn actualiser_postes(&self) {
        let etat = self.etat.borrow();
        let travails = etat.entreprise().map_or(Vec::new(), |e| e.travails.clone());
        let mut lignes = self.lignes.borrow_mut();
        if lignes.iter().map(|l| &l.travail).eq(travails.iter()) {
            return;
        }
        for l in lignes.drain(..) {
            l.bouton.destroy();
            l.nombre.destroy();
        }
        let px = |n| self.postes.from_dip_int(n);
        let grille = FlexGridSizer::builder(0, 2).with_vgap(px(4)).with_hgap(px(8)).build();
        grille.add_growable_col(0, 1);
        for t in travails {
            // Une esperluette seule soulignerait la lettre suivante.
            let libelle = t.libelle.replace('&', "&&");
            let bouton = Button::builder(&self.postes)
                .with_label(&libelle)
                .with_style(ButtonStyle::Left)
                .build();
            if let Some(b) = dessin::pastille(t.couleur, &t.code) {
                bouton.set_bitmap_bundle(&b, ButtonBitmapPosition::Left);
            }
            bouton.set_tooltip(&format!("Touche {}", t.code));
            let nombre = StaticText::builder(&self.postes)
                .with_label("365 j")
                .with_style(StaticTextStyle::AlignRight)
                .build();
            grille.add(&bouton, 1, SizerFlag::Expand, 0);
            grille.add(&nombre, 0, SizerFlag::AlignCenterVertical | SizerFlag::AlignRight, 0);
            let code = t.code.clone();
            bouton.on_click(move |_| {
                avec_fenetre(|f| f.affecter(Some(&code)));
            });
            lignes.push(LignePoste { travail: t, bouton, nombre });
        }
        self.postes.set_sizer(grille, true);
    }

    fn actualiser_panneau(&self) {
        let etat = self.etat.borrow();
        let nav = self.nav.borrow();
        let bilan: Vec<usize> = etat.bilan().into_iter().map(|(_, n)| n).collect();
        for (l, n) in self.lignes.borrow().iter().zip(bilan) {
            l.nombre.set_label(&format!("{n} j"));
            l.bouton.enable(!nav.selection.is_empty());
        }
        let choisis: Vec<_> = nav.selection.iter().filter_map(|d| etat.jour(*d)).collect();
        self.retablir.enable(choisis.iter().any(|j| j.perso()));
        let nom = |code: &Option<String>| {
            etat.travail(code.as_deref()).map_or("aucun poste", |t| t.libelle.as_str())
        };
        let (titre, details) = match choisis[..] {
            [] => (format!("Année {}", etat.annee()), AIDE_SELECTION.to_owned()),
            [j] => {
                let mut l = vec![format!("Poste : {}", nom(&j.code))];
                if j.perso() {
                    l.push(format!("Prévu par le cycle : {}", nom(&j.code_cycle)));
                }
                l.extend([&j.ferie, &j.vacances].into_iter().flatten().cloned());
                (dates::date_longue(j.date), l.join("\n"))
            }
            [premier, .., dernier] => (
                format!("{} jours choisis", choisis.len()),
                format!(
                    "Du {} au {}",
                    premier.date.format("%d/%m/%Y"),
                    dernier.date.format("%d/%m/%Y")
                ),
            ),
        };
        self.titre.set_label(&self.couper(&self.titre, &titre));
        self.details.set_label(&self.couper(&self.details, &details));
        self.lateral.layout();
    }

    /// Coupe un texte à la largeur du panneau. `StaticText::wrap` ne suffit
    /// pas : GTK garde alors la hauteur d'une seule ligne.
    fn couper(&self, controle: &StaticText, texte: &str) -> String {
        let place = self.lateral.from_dip_int(228);
        let mut res = String::new();
        for paragraphe in texte.lines() {
            let mut ligne = String::new();
            for mot in paragraphe.split(' ') {
                let essai = if ligne.is_empty() { mot.into() } else { format!("{ligne} {mot}") };
                if !ligne.is_empty() && controle.get_text_extent(&essai).width > place {
                    res.push_str(&ligne);
                    res.push('\n');
                    ligne = mot.into();
                } else {
                    ligne = essai;
                }
            }
            res.push_str(&ligne);
            res.push('\n');
        }
        res.trim_end().to_owned()
    }

    fn actualiser_statut(&self) {
        let etat = self.etat.borrow();
        let texte = match etat.zone_active() {
            Some(z) if self.telechargement.get() => format!("Vacances {z} : actualisation…"),
            Some(z) => {
                let cache = etat.stockage.cache_vacances(z, etat.annee());
                let connues = etat.jours().iter().any(|j| j.vacances.is_some());
                match cache {
                    _ if !connues => format!("Vacances {z} : pas de dates pour {}", etat.annee()),
                    Some(c) => {
                        format!("Vacances {z} : à jour du {}", c.telecharge_le.format("%d/%m/%Y"))
                    }
                    None => format!("Vacances {z} : dates fournies avec l'application"),
                }
            }
            None => String::new(),
        };
        self.statut.set_status_text(&texte, 1);
    }

    /// Taille du dessin : la fenêtre, sans descendre sous une taille lisible.
    fn taille_dessin(&self) -> Size {
        let t = self.calendrier.get_client_size();
        let min = match self.etat.borrow().reglages.vue {
            Vue::EnLigne => Size::new(12 * 74, 34 * 17),
            Vue::DeuxRangs => Size::new(6 * 90, 66 * 17),
            Vue::Mois => Size::new(460, 380),
        };
        let min = self.calendrier.from_dip(min);
        Size::new(t.width.max(min.width), t.height.max(min.height))
    }

    fn ajuster_defilement(&self) {
        const PAS: i32 = 10;
        let (visible, t) = (self.calendrier.get_client_size(), self.taille_dessin());
        let unites = |total: i32, vu: i32| if total > vu { (total + PAS - 1) / PAS } else { 0 };
        let voulu = (unites(t.width, visible.width), unites(t.height, visible.height));
        if voulu != self.etendue.replace(voulu) {
            let (x, y) = self.calendrier.get_view_start();
            self.calendrier.set_scrollbars(ScrollBarConfig {
                pixels_per_unit_x: PAS,
                pixels_per_unit_y: PAS,
                no_units_x: voulu.0,
                no_units_y: voulu.1,
                x_pos: x,
                y_pos: y,
                no_refresh: true,
            });
        }
    }

    /// Décalage du défilement, en pixels.
    fn decalage(&self) -> Point {
        let (x, y) = self.calendrier.get_view_start();
        let (px, py) = self.calendrier.get_scroll_pixels_per_unit();
        Point::new(x * px, y * py)
    }

    fn peindre(&self) {
        let dc = AutoBufferedPaintDC::new(&self.calendrier);
        dessin::effacer(&dc);
        let etat = self.etat.borrow();
        if etat.entreprise().is_none() {
            let texte = "Aucune entreprise. Créez-en une, ou importez un fichier .cal.";
            dc.set_text_foreground(self.calendrier.get_foreground_color());
            dc.draw_text(texte, 20, 20);
            return;
        }
        let o = self.decalage();
        let t = self.taille_dessin();
        let nav = self.nav.borrow();
        let ecran = Ecran {
            selection: &nav.selection,
            encre_titre: self.calendrier.get_foreground_color(),
        };
        let zone = rect(1 - o.x, 1 - o.y, t.width - 4, t.height - 4);
        let vue = etat.reglages.vue;
        let plan = dessin::dessiner(&dc, &etat, vue, nav.mois, zone, 1, Some(&ecran));
        *self.plan.borrow_mut() = plan;
    }

    // --------------------------------------------------------- Navigation

    fn choix_modifies(&self) {
        let r = self.etat.borrow_mut().choix_modifies();
        self.actualiser();
        self.verifier(r);
        self.telecharger_vacances(false);
    }

    fn changer_annee(&self, annee: i32) {
        self.nav.borrow_mut().vider();
        self.etat.borrow_mut().changer_annee(annee);
        self.actualiser();
        self.telecharger_vacances(false);
    }

    /// Année ou mois suivant (1) ou précédent (-1), selon la vue.
    fn avancer(&self, sens: i32) {
        let annee = self.etat.borrow().annee();
        if self.etat.borrow().reglages.vue != Vue::Mois {
            return self.changer_annee(annee + sens);
        }
        let mois = self.nav.borrow().mois as i32 + sens;
        self.nav.borrow_mut().mois = (mois - 1).rem_euclid(12) as u32 + 1;
        match mois {
            1..=12 => self.actualiser(),
            _ => self.changer_annee(annee + sens),
        }
    }

    fn aller_au(&self, d: NaiveDate) {
        let change = d.year() != self.etat.borrow().annee();
        self.etat.borrow_mut().changer_annee(d.year());
        self.nav.borrow_mut().choisir(d);
        self.actualiser();
        self.montrer(d);
        if change {
            self.telecharger_vacances(false);
        }
    }

    /// Fait défiler jusqu'au jour s'il est caché.
    fn montrer(&self, d: NaiveDate) {
        if self.etendue.get() == (0, 0) {
            return;
        }
        // Le plan doit correspondre au mois et à la vue qui viennent de changer.
        self.calendrier.update();
        let Some(r) = self.plan.borrow().case(d) else { return };
        let vu = self.calendrier.get_client_size();
        let (px, py) = self.calendrier.get_scroll_pixels_per_unit();
        let (x, y) = self.calendrier.get_view_start();
        let saut = |debut: i32, taille: i32, place: i32, pas: i32| match pas {
            0 => 0,
            _ if debut < 0 => debut.div_euclid(pas),
            _ if debut + taille > place => (debut + taille - place + pas - 1) / pas,
            _ => 0,
        };
        let dx = saut(r.x, r.width, vu.width, px);
        let dy = saut(r.y, r.height, vu.height, py);
        if (dx, dy) != (0, 0) {
            self.calendrier.scroll_coords(x + dx, y + dy);
            self.calendrier.refresh(false, None);
        }
    }

    fn selection_modifiee(&self) {
        self.nav.borrow_mut().survol = None;
        self.actualiser_panneau();
        self.calendrier.refresh(false, None);
    }

    fn souris(&self, e: &WindowEventData, action: Souris) {
        let position = match e {
            WindowEventData::MouseButton(b) => b.get_position(),
            WindowEventData::MouseMotion(m) => m.get_position(),
            _ => None,
        };
        let jour = position.and_then(|p| self.plan.borrow().date_a(p));
        let (ctrl, maj) = (get_key_state(WXK_CONTROL), get_key_state(WXK_SHIFT));
        let mut nav = self.nav.borrow_mut();
        match action {
            Souris::Enfonce => {
                self.calendrier.set_focus();
                let Some(d) = jour else {
                    nav.vider();
                    drop(nav);
                    return self.selection_modifiee();
                };
                if maj {
                    nav.etendre(d, ctrl);
                } else if ctrl {
                    if !nav.selection.remove(&d) {
                        nav.selection.insert(d);
                    }
                    nav.base = nav.selection.clone();
                    nav.ancre = Some(d);
                    nav.curseur = Some(d);
                } else if nav.selection.len() == 1 && nav.selection.contains(&d) {
                    // Un second clic sur le même jour le désélectionne, comme en C#.
                    nav.vider();
                    nav.ancre = Some(d);
                } else {
                    nav.choisir(d);
                }
                nav.glisser = (!maj).then_some((d, false));
            }
            Souris::Deplace => {
                if let (Some((origine, parti)), Some(d)) = (nav.glisser, jour)
                    && (parti || d != origine)
                {
                    nav.glisser = Some((origine, true));
                    if nav.curseur == Some(d) && parti {
                        return;
                    }
                    nav.etendre(d, true);
                    drop(nav);
                    return self.selection_modifiee();
                }
                if jour != nav.survol {
                    nav.survol = jour;
                    drop(nav);
                    self.calendrier.set_tooltip(&jour.map_or(String::new(), |d| self.bulle(d)));
                }
                return;
            }
            Souris::Relache => {
                nav.glisser = None;
                return;
            }
        }
        drop(nav);
        self.selection_modifiee();
    }

    fn bulle(&self, d: NaiveDate) -> String {
        let etat = self.etat.borrow();
        let Some(j) = etat.jour(d) else { return String::new() };
        let mut l = vec![dates::date_longue(d)];
        l.extend([&j.ferie, &j.vacances].into_iter().flatten().cloned());
        l.extend(etat.travail(j.code.as_deref()).map(|t| t.libelle.clone()));
        if let Some(t) = etat.travail(j.code_cycle.as_deref()).filter(|_| j.perso()) {
            l.push(format!("Prévu par le cycle : {}", t.libelle));
        }
        l.join("\n")
    }

    /// Touches de navigation ; renvoie vrai si la touche a servi.
    fn touche(&self, k: &KeyboardEvent) -> bool {
        let code = k.get_key_code().unwrap_or_default();
        if k.control_down() || k.alt_down() {
            return false;
        }
        let par_mois = self.etat.borrow().reglages.vue == Vue::Mois;
        let curseur = self.nav.borrow().curseur;
        let jours = |n: i64| {
            curseur.map(|d| if n < 0 { d - Days::new(-n as u64) } else { d + Days::new(n as u64) })
        };
        // En vue annuelle, une colonne est un mois ; en vue mensuelle, une ligne est une semaine.
        let cible = match (code, par_mois) {
            (WXK_UP, false) | (WXK_LEFT, true) => jours(-1),
            (WXK_DOWN, false) | (WXK_RIGHT, true) => jours(1),
            (WXK_UP, true) => jours(-7),
            (WXK_DOWN, true) => jours(7),
            (WXK_LEFT, false) => curseur.map(|d| d - Months::new(1)),
            (WXK_RIGHT, false) => curseur.map(|d| d + Months::new(1)),
            _ => None,
        };
        if let Some(d) = cible {
            if !(ANNEE_MIN..=ANNEE_MAX).contains(&d.year()) {
                return true;
            }
            let meme_annee = d.year() == self.etat.borrow().annee();
            if !k.shift_down() {
                self.aller_au(d);
            } else if meme_annee {
                {
                    let mut nav = self.nav.borrow_mut();
                    nav.etendre(d, false);
                    nav.mois = d.month();
                }
                self.actualiser();
                self.montrer(d);
            }
            return true;
        }
        match code {
            WXK_ESCAPE => {
                self.nav.borrow_mut().vider();
                self.selection_modifiee();
            }
            WXK_DELETE | WXK_BACK => self.affecter(None),
            WXK_PAGEUP => self.avancer(-1),
            WXK_PAGEDOWN => self.avancer(1),
            WXK_HOME => self.aller_au(dates::aujourdhui()),
            _ => return false,
        }
        true
    }

    /// Taper le code d'un poste l'affecte à la sélection.
    fn lettre(&self, k: &KeyboardEvent) -> bool {
        let c = k.get_unicode_key().and_then(|c| char::from_u32(c as u32));
        let Some(c) = c.filter(|c| !c.is_control()) else { return false };
        let code = c.to_string();
        let connu = self.etat.borrow().travail(Some(&code)).is_some();
        if connu && !self.nav.borrow().selection.is_empty() {
            self.affecter(Some(&code));
        }
        connu
    }

    fn affecter(&self, code: Option<&str>) {
        let jours: Vec<NaiveDate> = self.nav.borrow().selection.iter().copied().collect();
        if jours.is_empty() {
            return;
        }
        let r = self.etat.borrow_mut().affecter(jours, code);
        self.selection_modifiee();
        self.calendrier.set_focus();
        self.verifier(r);
    }

    // ----------------------------------------------------------- Vacances

    fn telecharger_vacances(&self, forcer: bool) {
        if self.telechargement.get() {
            return;
        }
        let demande = {
            let etat = self.etat.borrow();
            if forcer {
                etat.zone_active().map(|z| (z.to_owned(), etat.annee()))
            } else {
                let d = etat.vacances_a_actualiser();
                d.filter(|d| !self.tentes.borrow().contains(d))
            }
        };
        let Some((zone, annee)) = demande else { return };
        self.tentes.borrow_mut().insert((zone.clone(), annee));
        self.telechargement.set(true);
        self.actualiser_statut();
        std::thread::spawn(move || {
            let resultat = vacances::telecharger(&zone, annee);
            wxdragon::call_after(Box::new(move || {
                avec_fenetre(|f| f.vacances_recues(&zone, annee, resultat, forcer));
            }));
            wake_up_idle();
        });
    }

    fn vacances_recues(
        &self,
        zone: &str,
        annee: i32,
        resultat: Result<Vec<Periode>, String>,
        demande: bool,
    ) {
        self.telechargement.set(false);
        let r = resultat.and_then(|p| self.etat.borrow_mut().vacances_recues(zone, annee, p));
        self.actualiser();
        match r {
            Ok(()) => {}
            // Sans réseau, les dates embarquées suffisent : ne déranger que sur demande.
            Err(e) if demande => {
                self.verifier(Err(format!(
                    "Vacances scolaires : téléchargement impossible.\n\n{e}"
                )));
            }
            Err(_) => self.informer("Vacances scolaires : téléchargement impossible"),
        }
        // L'année ou la zone a pu changer entre-temps.
        self.telecharger_vacances(false);
    }

    // -------------------------------------------------------- Mise à jour

    /// `demande` : par le menu, donc répondre dans tous les cas.
    fn chercher_maj(&self, demande: bool) {
        std::thread::spawn(move || {
            let resultat = maj::chercher();
            wxdragon::call_after(Box::new(move || {
                avec_fenetre(|f| f.maj_recue(resultat, demande));
            }));
            wake_up_idle();
        });
    }

    fn maj_recue(&self, resultat: Result<Option<String>, String>, demande: bool) {
        match resultat {
            Ok(Some(v)) => {
                let texte =
                    format!("La version {v} est disponible (vous avez la {}).", maj::ACTUELLE);
                self.annoncer(&texte, TELECHARGER, "Télécharger");
            }
            Ok(None) if demande => {
                let texte = format!("Vous avez la dernière version ({}).", maj::ACTUELLE);
                message(
                    &self.cadre,
                    &texte,
                    MessageDialogStyle::OK | MessageDialogStyle::IconInformation,
                );
            }
            Err(e) if demande => {
                self.verifier(Err(format!("Recherche de mise à jour impossible.\n\n{e}")));
            }
            _ => {}
        }
    }

    /// Bandeau en haut de la fenêtre, avec un bouton d'action et « Fermer ».
    fn annoncer(&self, texte: &str, bouton: Id, etiquette: &str) {
        for id in [OUVRIR, TELECHARGER, FERMER] {
            if self.avis.has_button_id(id) {
                self.avis.remove_button(id);
            }
        }
        self.avis.add_button(bouton, etiquette);
        // wxWidgets retire sa croix dès qu'il y a un autre bouton.
        self.avis.add_button(FERMER, "Fermer");
        self.avis.show_message(texte, InfoBarStyle::Information);
    }

    // ---------------------------------------------------------- Commandes

    fn commande(self: &Rc<Self>, id: Id) {
        match id {
            IMPORTER => self.demander_import(),
            EXPORTER_CAL => self.exporter_cal(),
            PDF => self.exporter(Format::Pdf),
            EXCEL => self.exporter(Format::Excel),
            HTML => self.exporter(Format::Html),
            AGENDA => self.exporter(Format::Agenda),
            IMPRIMER => {
                Printer::new(None).print(
                    Some(&self.cadre),
                    TITRE,
                    Page { etat: self.clone() },
                    true,
                );
            }
            NOUVELLE => self.editer(Edition::nouveau()),
            MODIFIER => {
                let e = self.etat.borrow().entreprise().map(Edition::depuis);
                if let Some(e) = e {
                    self.editer(e);
                }
            }
            SUPPRIMER => self.supprimer(),
            RESTAURER => self.restaurer(),
            EN_LIGNE => self.changer_vue(Vue::EnLigne),
            DEUX_RANGS => self.changer_vue(Vue::DeuxRangs),
            VUE_MOIS => self.changer_vue(Vue::Mois),
            TITRE_ANNEE => self.regler(|r| r.titre_annee = !r.titre_annee),
            PANNEAU => self.regler(|r| r.panneau = !r.panneau),
            ACTUALISER => self.telecharger_vacances(true),
            DOSSIER => {
                let dossier = self.etat.borrow().stockage.dossier().to_owned();
                self.verifier(open::that_detached(dossier).map_err(|e| e.to_string()));
            }
            MAJ => self.chercher_maj(true),
            MAJ_AUTO => self.regler(|r| r.maj = !r.maj),
            RACCOURCIS => raccourcis(&self.cadre),
            ID_ABOUT => a_propos(&self.cadre),
            ID_EXIT => self.cadre.close(false),
            _ => {}
        }
    }

    fn changer_vue(&self, vue: Vue) {
        self.regler(|r| r.vue = vue);
        // Un bouton de la barre qui vient d'être masqué garderait sinon le clavier.
        self.calendrier.set_focus();
    }

    fn regler(&self, modifier: impl FnOnce(&mut crate::stockage::Reglages)) {
        modifier(&mut self.etat.borrow_mut().reglages);
        self.choix_modifies();
    }

    /// Boîte « Enregistrer sous » ; ajoute l'extension si elle manque.
    fn demander_fichier(&self, titre: &str, nom: &str, extension: &str) -> Option<PathBuf> {
        let d = FileDialog::builder(&self.cadre)
            .with_message(titre)
            .with_default_file(nom)
            .with_wildcard(&format!("*.{extension}|*.{extension}"))
            .with_style(FileDialogStyle::Save | FileDialogStyle::OverwritePrompt)
            .build();
        if d.show_modal() != ID_OK {
            return None;
        }
        let chemin = PathBuf::from(d.get_path()?);
        if chemin.extension().is_some_and(|e| e.eq_ignore_ascii_case(extension)) {
            return Some(chemin);
        }
        let mut nom = chemin.into_os_string();
        nom.push(format!(".{extension}"));
        Some(nom.into())
    }

    fn exporter(&self, f: Format) {
        let nom = export::nom_propose(&self.etat.borrow(), f);
        let titre = format!("Exporter en {}", f.nom());
        let Some(chemin) = self.demander_fichier(&titre, &nom, f.extension()) else { return };
        let portrait = self.menus.as_ref().is_some_and(|m| m.is_item_checked(PORTRAIT));
        let o = if portrait { MiseEnPage::Portrait } else { MiseEnPage::Paysage };
        let r = export::ecrire(&self.etat.borrow(), f, o, &chemin);
        if r.is_ok() {
            self.annoncer(&format!("Enregistré : {}", chemin.display()), OUVRIR, "Ouvrir");
            *self.fichier.borrow_mut() = Some(chemin);
        }
        self.verifier(r);
    }

    fn exporter_cal(&self) {
        let Some(e) = self.etat.borrow().entreprise().cloned() else { return };
        let nom = format!("{}.cal", nom_sur(&e.nom));
        let Some(chemin) = self.demander_fichier("Exporter le calendrier", &nom, "cal") else {
            return;
        };
        match ecrire_fichier(&chemin, calxml::ecrire(&e).as_bytes()) {
            Ok(()) => self.informer(&format!("Enregistré : {}", chemin.display())),
            Err(e) => self.verifier(Err(format!("{} : {e}", chemin.display()))),
        }
    }

    fn demander_import(&self) {
        let d = FileDialog::builder(&self.cadre)
            .with_message("Importer un calendrier")
            .with_wildcard("Calendriers (*.cal)|*.cal;*.CAL|Tous les fichiers|*")
            .with_style(FileDialogStyle::Open | FileDialogStyle::FileMustExist)
            .build();
        if d.show_modal() == ID_OK
            && let Some(chemin) = d.get_path()
        {
            self.importer(Path::new(&chemin));
        }
    }

    fn importer(&self, chemin: &Path) {
        let lu = std::fs::read(chemin).map_err(|e| e.to_string()).and_then(|o| calxml::lire(&o));
        let e = match lu {
            Ok(e) => e,
            Err(e) => return self.verifier(Err(format!("Import de {} : {e}", chemin.display()))),
        };
        let libre = self.etat.borrow().nom_libre(&e.nom, None);
        let question = format!("Une entreprise « {} » existe déjà. La remplacer ?", e.nom);
        if !libre && !confirmer(&self.cadre, &question, "Remplacer") {
            return;
        }
        if self.enregistrer(&e, &Renommages::default()).is_ok() {
            self.informer(&format!("« {} » importée : {} équipe(s).", e.nom, e.equipes.len()));
        }
    }

    fn enregistrer(&self, e: &Entreprise, r: &Renommages) -> Result<(), ()> {
        let res = self.etat.borrow_mut().enregistrer(e, r);
        self.nav.borrow_mut().vider();
        self.actualiser();
        let ok = res.is_ok();
        self.verifier(res);
        ok.then_some(()).ok_or(())
    }

    fn editer(self: &Rc<Self>, edition: Edition) {
        if let Some((e, r)) = editeur::ouvrir(&self.cadre, self, edition)
            && self.enregistrer(&e, &r).is_ok()
        {
            self.informer(&format!("« {} » enregistrée.", e.nom));
        }
    }

    fn supprimer(&self) {
        let nom = self.etat.borrow().reglages.entreprise.clone();
        let question = format!(
            "Supprimer « {nom} » ?\n\nSon calendrier et ses jours modifiés seront effacés."
        );
        if confirmer(&self.cadre, &question, "Supprimer") {
            self.nav.borrow_mut().vider();
            let r = self.etat.borrow_mut().supprimer_entreprise();
            self.actualiser();
            self.verifier(r);
        }
    }

    fn restaurer(&self) {
        let question = "Restaurer les calendriers d'origine ?\n\nLes 11 calendriers fournis sont \
                        recréés. Ceux que vous avez modifiés sous le même nom sont remplacés.";
        if confirmer(&self.cadre, question, "Restaurer") {
            let r = self.etat.borrow_mut().restaurer_calendriers();
            self.actualiser();
            self.verifier(r);
        }
    }
}

enum Souris {
    Enfonce,
    Deplace,
    Relache,
}

fn avec_fenetre(action: impl FnOnce(&Rc<Fenetre>)) {
    let f = FENETRE.with(|x| x.borrow().clone());
    if let Some(f) = f.filter(|f| f.cadre.is_valid()) {
        action(&f);
    }
}

fn petit_bouton(parent: &Panel, texte: &str) -> Button {
    let t = Size::new(parent.from_dip_int(36), -1);
    Button::builder(parent).with_label(texte).with_size(t).build()
}

/// Icône de la fenêtre, livrée en pixels bruts pour éviter un décodeur d'images.
fn icone() -> Option<Bitmap> {
    Bitmap::from_rgba(include_bytes!("../../assets/icone/calendrier-64.rgba"), 64, 64)
}

fn menus() -> MenuBar {
    let fichier = Menu::builder()
        .append_item(IMPORTER, "&Importer un calendrier…\tCtrl+O", "")
        .append_item(EXPORTER_CAL, "Exporter le &calendrier (.cal)…", "")
        .append_separator()
        .append_item(PDF, "Exporter en &PDF…", "")
        .append_item(EXCEL, "Exporter en &Excel…", "")
        .append_item(HTML, "Exporter en &HTML…", "")
        .append_item(AGENDA, "Exporter vers un &agenda (.ics)…", "")
        .append_check_item(PORTRAIT, "Exporter en por&trait (2 rangées)", "")
        .append_separator()
        .append_item(IMPRIMER, "I&mprimer…\tCtrl+P", "")
        .append_separator()
        .append_item(ID_EXIT, "&Quitter\tCtrl+Q", "")
        .build();
    let entreprises = Menu::builder()
        .append_item(NOUVELLE, "&Nouvelle entreprise…\tCtrl+N", "")
        .append_item(MODIFIER, "&Modifier…\tCtrl+E", "")
        .append_item(SUPPRIMER, "&Supprimer…", "")
        .append_separator()
        .append_item(RESTAURER, "&Restaurer les calendriers d'origine…", "")
        .build();
    let affichage = Menu::builder()
        .append_radio_item(EN_LIGNE, "Année sur &une rangée\tCtrl+1", "")
        .append_radio_item(DEUX_RANGS, "Année sur &deux rangées\tCtrl+2", "")
        .append_radio_item(VUE_MOIS, "&Mois\tCtrl+3", "")
        .append_separator()
        .append_check_item(TITRE_ANNEE, "Afficher l'&année", "")
        .append_check_item(PANNEAU, "Afficher le &panneau latéral\tF9", "")
        .append_separator()
        .append_item(ACTUALISER, "Actualiser les &vacances scolaires\tF5", "")
        .build();
    let aide = Menu::builder()
        .append_item(RACCOURCIS, "&Raccourcis\tF1", "")
        .append_item(DOSSIER, "Ouvrir le &dossier des données", "")
        .append_separator()
        .append_item(MAJ, "Rechercher une &mise à jour…", "")
        .append_check_item(MAJ_AUTO, "&Vérifier au démarrage", "")
        .append_separator()
        .append_item(ID_ABOUT, "À &propos", "")
        .build();
    MenuBar::builder()
        .append(fichier, "&Fichier")
        .append(entreprises, "&Entreprises")
        .append(affichage, "&Affichage")
        .append(aide, "A&ide")
        .build()
}

fn raccourcis(parent: &Frame) {
    let texte = "Lettre du poste : affecte ce poste aux jours choisis\n\
        Suppr : rétablit le cycle\n\
        Flèches : déplace la sélection (Maj pour l'étendre)\n\
        Page préc. / Page suiv. : année ou mois précédent, suivant\n\
        Début : aujourd'hui\n\
        Échap : annule la sélection";
    message(parent, texte, MessageDialogStyle::OK | MessageDialogStyle::IconInformation);
}

fn a_propos(parent: &Frame) {
    let texte = format!(
        "{TITRE} {}\n\
         © 2026 Mickaël Picaud\n\n\
         Logiciel libre sous licence GNU GPL version 3, fourni sans aucune garantie.\n\
         https://www.gnu.org/licenses/gpl-3.0.html\n\n\
         Vacances scolaires : ministère de l'Éducation nationale, Licence Ouverte 2.0.",
        env!("CARGO_PKG_VERSION")
    );
    message(parent, &texte, MessageDialogStyle::OK | MessageDialogStyle::IconInformation);
}
