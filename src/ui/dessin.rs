//! Dessin du calendrier, commun à l'écran et à l'impression.
//!
//! Les polices sont celles du système. Leur taille est choisie en mesurant le
//! texte, ce qui marche quelle que soit la résolution de l'écran ou du papier.

use crate::dates::{self, JOURS, MOIS, date_cellule};
use crate::etat::{Etat, Jour};
use crate::modele::texte_clair_sur;
use crate::stockage::Vue;
use chrono::{Datelike, NaiveDate};
use std::collections::BTreeSet;
use wxdragon::dc::PolygonFillMode;
use wxdragon::prelude::*;

const PAPIER: Colour = Colour { r: 255, g: 255, b: 255, a: 255 };
const ENCRE: Colour = Colour { r: 0, g: 0, b: 0, a: 255 };
const TRAIT: Colour = Colour { r: 0xA8, g: 0xA8, b: 0xA8, a: 255 };
/// Couleurs de la version C# : dimanches et fériés, vacances, aujourd'hui.
const ROUGE: Colour = Colour { r: 0xD0, g: 0, b: 0, a: 255 };
const VACANCES: Colour = Colour { r: 0xD3, g: 0xD3, b: 0xD3, a: 255 };
const AUJOURDHUI: Colour = Colour { r: 0x90, g: 0xEE, b: 0x90, a: 255 };

pub fn couleur(argb: u32) -> Colour {
    let [_, r, v, b] = argb.to_be_bytes();
    Colour::new(r, v, b, 255)
}

pub fn encre_sur(argb: u32) -> Colour {
    if texte_clair_sur(argb) { PAPIER } else { ENCRE }
}

pub fn rect(x: i32, y: i32, l: i32, h: i32) -> Rect {
    Rect { x, y, width: l, height: h }
}

fn contient(r: &Rect, p: Point) -> bool {
    (r.x..r.x + r.width).contains(&p.x) && (r.y..r.y + r.height).contains(&p.y)
}

/// Prépare une zone dessinée par le programme. GTK peint lui-même le fond du
/// thème, sans scintiller ; sous Windows, `effacer` s'en charge.
pub fn preparer(zone: &ScrolledWindow) {
    if cfg!(windows) {
        zone.set_background_style(BackgroundStyle::Paint);
    }
}

pub fn effacer(dc: &dyn DeviceContext) {
    if cfg!(windows) {
        dc.set_background(SystemSettings::get_colour(SystemColour::BtnFace));
        dc.clear();
    }
}

/// Emplacement de chaque jour dessiné.
#[derive(Default)]
pub struct Plan {
    pub cases: Vec<(NaiveDate, Rect)>,
}

impl Plan {
    pub fn date_a(&self, p: Point) -> Option<NaiveDate> {
        self.cases.iter().find(|(_, r)| contient(r, p)).map(|(d, _)| *d)
    }

    pub fn case(&self, d: NaiveDate) -> Option<Rect> {
        self.cases.iter().find(|(x, _)| *x == d).map(|(_, r)| *r)
    }
}

/// Plus grande police du système avec laquelle `modele` tient dans `l` x `h`.
pub fn police(dc: &dyn DeviceContext, modele: &str, l: i32, h: i32, gras: bool) -> Font {
    let mut f = SystemSettings::get_font(SystemFont::DefaultGuiFont).unwrap_or_default();
    if gras {
        f.set_weight(FontWeight::Bold);
    }
    let mut mesurer = |taille: i32| {
        f.set_point_size(taille);
        let (tl, th, ..) = dc.get_full_text_extent(modele, Some(&f));
        (tl.max(1), th.max(1))
    };
    let (l10, h10) = mesurer(10);
    let mut taille = (10 * l / l10).min(10 * h / h10).clamp(5, 200);
    while taille > 5 {
        let (tl, th) = mesurer(taille);
        if tl <= l && th <= h {
            break;
        }
        taille -= 1;
    }
    f.set_point_size(taille);
    f
}

/// Pinceau commun aux fonctions de dessin.
struct Dessin<'a> {
    dc: &'a dyn DeviceContext,
}

impl Dessin<'_> {
    fn fond(&self, r: Rect, c: Colour) {
        self.dc.set_pen(c, 1, PenStyle::Transparent);
        self.dc.set_brush(c, BrushStyle::Solid);
        self.dc.draw_rectangle(r.x, r.y, r.width, r.height);
    }

    fn cadre(&self, r: Rect, c: Colour, epaisseur: i32) {
        self.dc.set_pen(c, epaisseur, PenStyle::Solid);
        self.dc.set_brush(c, BrushStyle::Transparent);
        self.dc.draw_rectangle(r.x, r.y, r.width, r.height);
    }

    fn ligne(&self, x1: i32, y1: i32, x2: i32, y2: i32, epaisseur: i32) {
        self.dc.set_pen(TRAIT, epaisseur, PenStyle::Solid);
        self.dc.draw_line(x1, y1, x2, y2);
    }

    /// Texte centré ; tronqué s'il dépasse, ce qui n'arrive qu'aux libellés saisis.
    fn centre(&self, r: Rect, texte: &str, f: &Font, encre: Colour) {
        self.dc.set_font(f);
        self.dc.set_text_foreground(encre);
        let (mut l, h) = self.dc.get_text_extent(texte);
        let mut affiche = texte.to_owned();
        let mut garde = texte;
        while l > r.width {
            // Un caractère de moins à chaque tour, jusqu'au texte vide.
            let Some((fin, _)) = garde.char_indices().next_back() else { return };
            garde = &garde[..fin];
            affiche = format!("{}…", garde.trim_end());
            l = self.dc.get_text_extent(&affiche).0;
        }
        self.dc.draw_text(&affiche, r.x + (r.width - l) / 2, r.y + (r.height - h) / 2);
    }

    /// Coin supérieur droit marqué : jour modifié à la main.
    fn coin_perso(&self, r: Rect) {
        let c = (r.height * 2 / 5).clamp(5, r.height);
        let d = r.x + r.width;
        let points = [(d - c, r.y), (d, r.y), (d, r.y + c)];
        let points = points.map(|(x, y)| wxdragon::dc::Point::new(x, y));
        let bleu = Colour::new(0x15, 0x65, 0xC0, 255);
        self.dc.set_pen(bleu, 1, PenStyle::Transparent);
        self.dc.set_brush(bleu, BrushStyle::Solid);
        self.dc.draw_polygon(&points, 0, 0, PolygonFillMode::OddEven);
    }
}

fn encre_date(j: &Jour) -> Colour {
    if j.dimanche() || j.ferie.is_some() { ROUGE } else { ENCRE }
}

fn fond_date(j: &Jour, ecran: bool) -> Colour {
    if ecran && j.date == dates::aujourdhui() {
        AUJOURDHUI
    } else if j.vacances.is_some() {
        VACANCES
    } else {
        PAPIER
    }
}

/// Ce que l'écran affiche en plus du papier.
pub struct Ecran<'a> {
    pub selection: &'a BTreeSet<NaiveDate>,
    pub encre_titre: Colour,
}

/// Dessine la vue dans `zone`. `unite` vaut un pixel à l'écran, et davantage
/// sur une imprimante, pour garder des traits visibles.
pub fn dessiner(
    dc: &dyn DeviceContext,
    etat: &Etat,
    vue: Vue,
    mois: u32,
    zone: Rect,
    unite: i32,
    ecran: Option<&Ecran>,
) -> Plan {
    dc.set_background_mode(BackgroundMode::Transparent);
    let d = Dessin { dc };
    let plan = match vue {
        Vue::Mois => dessiner_mois(&d, etat, mois, zone, unite, ecran),
        _ => dessiner_annee(&d, etat, vue == Vue::DeuxRangs, zone, unite, ecran),
    };
    if let Some(e) = ecran {
        let c = SystemSettings::get_colour(SystemColour::Highlight);
        for (_, r) in plan.cases.iter().filter(|(x, _)| e.selection.contains(x)) {
            d.cadre(rect(r.x + 1, r.y + 1, r.width - 1, r.height - 1), c, 3 * unite);
        }
    }
    plan
}

fn dessiner_annee(
    d: &Dessin,
    etat: &Etat,
    deux_rangs: bool,
    zone: Rect,
    unite: i32,
    ecran: Option<&Ecran>,
) -> Plan {
    let (colonnes, rangees) = if deux_rangs { (6, 2) } else { (12, 1) };
    // Hauteurs en dixièmes de ligne : titre de 2,2 lignes, sinon 1 entre deux rangées.
    let avec_titre = etat.reglages.titre_annee && ecran.is_some();
    let entre = if avec_titre {
        22
    } else if deux_rangs {
        10
    } else {
        0
    };
    let l = zone.width / colonnes;
    let h = 10 * zone.height / (320 * rangees + entre);
    let espace = h * entre / 10;
    let x0 = zone.x + (zone.width - l * colonnes) / 2;
    let coupe = l * 55 / 100;

    if let Some(e) = ecran.filter(|_| avec_titre) {
        // Au-dessus du calendrier, ou entre les deux rangées comme dans l'original.
        let y = if deux_rangs { zone.y + 32 * h } else { zone.y };
        let r = rect(x0, y, l * colonnes, espace);
        let annee = etat.annee().to_string();
        d.centre(r, &annee, &police(d.dc, &annee, r.width, espace, false), e.encre_titre);
    }
    let marge = 4 * unite;
    let normal = police(d.dc, "mer 30", coupe - marge, h - unite, false);
    let gras = police(d.dc, "mer 30", coupe - marge, h - unite, true);
    let entete_f = police(d.dc, "Septembre", l - marge, h - unite, true);

    let mut plan = Plan { cases: Vec::with_capacity(366) };
    for m in 1..=12_u32 {
        let i = m as i32 - 1;
        let y0 = match (deux_rangs, avec_titre) {
            (true, _) => zone.y + (i / colonnes) * (32 * h + espace),
            (false, _) => zone.y + espace,
        };
        let x = x0 + (i % colonnes) * l;
        d.fond(rect(x, y0, l, 32 * h), PAPIER);
        let entete = rect(x, y0, l, h);
        d.centre(entete, MOIS[i as usize], &entete_f, ENCRE);
        let jours = etat.mois(m);
        for (n, j) in (1..).zip(jours) {
            let y = y0 + n * h;
            let (date, poste) = (rect(x, y, coupe, h), rect(x + coupe, y, l - coupe, h));
            d.fond(date, fond_date(j, ecran.is_some()));
            let f = if j.ferie.is_some() { &gras } else { &normal };
            d.centre(date, &date_cellule(j.date), f, encre_date(j));
            if let Some(t) = etat.travail(j.code.as_deref()) {
                d.fond(poste, couleur(t.couleur));
                let f = if j.perso() { &gras } else { &normal };
                d.centre(poste, &t.code, f, encre_sur(t.couleur));
            }
            if j.perso() {
                d.coin_perso(poste);
            }
            plan.cases.push((j.date, rect(x, y, l, h)));
        }
        // Filets après les fonds, pour ne pas être recouverts.
        let bas = y0 + (jours.len() as i32 + 1) * h;
        for n in 1..=jours.len() as i32 + 1 {
            d.ligne(x, y0 + n * h, x + l, y0 + n * h, unite);
        }
        d.ligne(x + coupe, y0 + h, x + coupe, bas, unite);
        d.cadre(rect(x, y0, l + 1, 32 * h + 1), ENCRE, 2 * unite);
        d.cadre(rect(x, y0, l + 1, h + 1), ENCRE, 2 * unite);
    }
    plan
}

fn dessiner_mois(
    d: &Dessin,
    etat: &Etat,
    mois: u32,
    zone: Rect,
    unite: i32,
    ecran: Option<&Ecran>,
) -> Plan {
    let titre_h = zone.height / 11;
    let jours_h = zone.height / 20;
    let encre = ecran.map_or(ENCRE, |e| e.encre_titre);
    let nom = format!("{} {}", MOIS[mois as usize - 1], etat.annee());
    let titre = rect(zone.x, zone.y, zone.width, titre_h);
    let f = police(d.dc, "Septembre 2026", titre.width, titre_h * 9 / 10, false);
    d.centre(titre, &nom, &f, encre);

    let jours = etat.mois(mois);
    let vides = dates::indice_semaine(jours[0].date) as i32;
    let semaines = (vides + jours.len() as i32 + 6) / 7;
    let l = zone.width / 7;
    let h = (zone.height - titre_h - jours_h - 2 * unite) / semaines;
    let haut = zone.y + titre_h;
    let papier = rect(zone.x, haut, 7 * l, jours_h + semaines * h);
    d.fond(papier, PAPIER);

    let bandeau_h = (h / 4).max(jours_h * 4 / 5);
    let gras = police(d.dc, "mer 30", l, jours_h * 9 / 10, true);
    let normal = police(d.dc, "mer 30", l, bandeau_h * 9 / 10, false);
    let ferie = police(d.dc, "mer 30", l, bandeau_h * 9 / 10, true);
    let petit = police(d.dc, "Journée nationale", l * 7 / 10, bandeau_h * 3 / 4, false);
    let corps_h = h - bandeau_h;
    let nombre_l = d.dc.get_full_text_extent("30", Some(&ferie)).0 + 6 * unite;
    let code_f = police(d.dc, "mm", l / 2, corps_h * 6 / 10, true);
    let libelle_f = police(d.dc, "Après-midi", l * 8 / 10, (corps_h * 3 / 10).min(jours_h), false);

    for (i, nom) in JOURS.iter().enumerate() {
        let r = rect(zone.x + i as i32 * l, haut, l, jours_h);
        d.centre(r, nom, &gras, if i == 6 { ROUGE } else { ENCRE });
    }
    let mut plan = Plan { cases: Vec::with_capacity(31) };
    for (i, j) in (vides..).zip(jours) {
        let case = rect(zone.x + (i % 7) * l, haut + jours_h + (i / 7) * h, l, h);
        let bandeau = rect(case.x, case.y, l, bandeau_h);
        d.fond(bandeau, fond_date(j, ecran.is_some()));
        let f = if j.ferie.is_some() { &ferie } else { &normal };
        let nombre = rect(case.x + 2 * unite, case.y, nombre_l, bandeau_h);
        d.centre(nombre, &j.date.day().to_string(), f, encre_date(j));
        if let Some(nom) = &j.ferie {
            let r =
                rect(case.x + nombre_l + 2 * unite, case.y, l - nombre_l - 6 * unite, bandeau_h);
            d.centre(r, nom, &petit, ROUGE);
        }
        let corps = rect(case.x, case.y + bandeau_h, l, corps_h);
        if let Some(t) = etat.travail(j.code.as_deref()) {
            let encre = encre_sur(t.couleur);
            d.fond(corps, couleur(t.couleur));
            let code_h = corps_h * 62 / 100;
            d.centre(rect(corps.x, corps.y, l, code_h), &t.code, &code_f, encre);
            let bas = rect(corps.x + 2, corps.y + code_h, l - 4, corps_h - code_h);
            d.centre(bas, &t.libelle, &libelle_f, encre);
        }
        if j.perso() {
            d.coin_perso(rect(corps.x, corps.y, l, corps_h.min(bandeau_h)));
        }
        plan.cases.push((j.date, case));
    }
    for (_, r) in &plan.cases {
        d.cadre(rect(r.x, r.y, r.width + 1, r.height + 1), TRAIT, unite);
    }
    d.cadre(rect(papier.x, papier.y, papier.width + 1, papier.height + 1), ENCRE, 2 * unite);
    plan
}

/// Pastille « code sur sa couleur », en deux résolutions.
pub fn pastille(argb: u32, code: &str) -> Option<BitmapBundle> {
    let image = |echelle: i32| {
        let (l, h) = (28 * echelle, 20 * echelle);
        let mut b = Bitmap::new(l, h)?;
        let mut dc = MemoryDC::new();
        dc.select_object(&mut b);
        dc.set_background_mode(BackgroundMode::Transparent);
        let d = Dessin { dc: &dc };
        d.fond(rect(0, 0, l, h), couleur(argb));
        d.cadre(rect(0, 0, l, h), TRAIT, echelle);
        let f = police(&dc, "mm", l - 4 * echelle, h - 2 * echelle, true);
        d.centre(rect(0, 0, l, h), code, &f, encre_sur(argb));
        drop(dc);
        // GDI laisse la couche alpha à zéro : l'image serait invisible sous Windows.
        let mut pixels = b.get_rgba_data()?;
        pixels.chunks_exact_mut(4).for_each(|p| p[3] = 255);
        Bitmap::from_rgba(&pixels, l as u32, h as u32)
    };
    Some(BitmapBundle::from_bitmaps(&[image(1)?, image(2)?]))
}

// ------------------------------------------------------------- Impression

/// Page imprimée : 12 mois côte à côte en paysage, deux rangées en portrait.
pub struct Page {
    pub etat: std::rc::Rc<super::Fenetre>,
}

impl Printout for Page {
    fn on_print_page(&mut self, dc: &GenericDC, _page: i32) -> bool {
        let etat = self.etat.etat.borrow();
        let (l, h) = dc.get_size();
        let marge = l.min(h) / 22;
        let unite = (l.max(h) / 1600).max(1);
        let (x, large) = (marge, l - 2 * marge);
        dc.set_background_mode(BackgroundMode::Transparent);
        let d = Dessin { dc };

        // Titre, légende, calendrier, mention.
        let ligne = l.min(h) / 24;
        let titre = format!("{} - {}", etat.annee(), etat.titre());
        let f = police(dc, &titre, large, ligne, true);
        d.centre(rect(x, marge, large, ligne), &titre, &f, ENCRE);
        let y = marge + ligne + ligne / 4;
        let legende: Vec<_> = etat.bilan().into_iter().filter(|(_, n)| *n > 0).collect();
        if !legende.is_empty() {
            let part = large / legende.len() as i32;
            let (carre, haut) = (ligne, ligne * 2 / 3);
            let f = police(dc, "Après-midi (365 j)", part - carre - 4 * unite, haut, false);
            for (i, (t, n)) in (0..).zip(&legende) {
                let r = rect(x + i * part, y, carre, haut);
                d.fond(r, couleur(t.couleur));
                d.cadre(r, ENCRE, unite);
                d.centre(r, &t.code, &f, encre_sur(t.couleur));
                let texte = rect(r.x + carre, y, part - carre, haut);
                d.centre(texte, &format!("{} ({n} j)", t.libelle), &f, ENCRE);
            }
        }
        let y = y + ligne;
        let pied = ligne / 2;
        let vue = if l > h { Vue::EnLigne } else { Vue::DeuxRangs };
        let zone = rect(x, y, large, h - marge - pied - y);
        dessiner(dc, &etat, vue, 1, zone, unite, None);
        let mention = crate::export::mention(&etat);
        let f = police(dc, &mention, large, pied, false);
        d.centre(rect(x, h - marge - pied, large, pied), &mention, &f, ENCRE);
        true
    }

    /// wxWidgets numérote la première page 0 sous GTK, 1 sous Windows.
    fn has_page(&mut self, page: i32) -> bool {
        page <= 1
    }

    fn get_page_info(&mut self) -> (i32, i32, i32, i32) {
        (1, 1, 1, 1)
    }
}
