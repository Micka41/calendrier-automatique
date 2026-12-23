//! Classeur Excel d'une feuille, même grille que l'écran.

use super::{GRIS_VACANCES, Orientation, ROUGE, mention, rvb};
use crate::dates::{MOIS, date_cellule};
use crate::etat::Etat;
use crate::modele::texte_clair_sur;
use rust_xlsxwriter::{Color, Format, FormatAlign, FormatBorder, Workbook, XlsxError};

pub fn construire(etat: &Etat, orientation: Orientation) -> Result<Vec<u8>, String> {
    remplir(etat, orientation).map_err(|e| e.to_string())
}

fn remplir(etat: &Etat, orientation: Orientation) -> Result<Vec<u8>, XlsxError> {
    let mut classeur = Workbook::new();
    let f = classeur.add_worksheet();
    f.set_name(etat.annee().to_string())?;
    let rangees = orientation.rangees();
    let colonnes = 2 * rangees[0].clone().count() as u16;

    let base = Format::new()
        .set_font_name("Arial")
        .set_font_size(8)
        .set_align(FormatAlign::Center)
        .set_align(FormatAlign::VerticalCenter);
    let cellule = base.clone().set_border(FormatBorder::Thin).set_border_color(Color::Gray);
    let entete = base.clone().set_bold().set_border(FormatBorder::Medium);

    let titre = base.clone().set_font_size(16).set_bold();
    let texte = format!("{} - {}", etat.annee(), etat.titre());
    f.merge_range(0, 0, 0, colonnes - 1, &texte, &titre)?;
    f.set_row_height(0, 24)?;

    for c in 0..colonnes {
        f.set_column_width(c, if c % 2 == 0 { 7.0 } else { 5.0 })?;
    }

    let mut haut = 1;
    for mois in rangees {
        for (i, m) in mois.clone().enumerate() {
            let c = 2 * i as u16;
            f.merge_range(haut, c, haut, c + 1, MOIS[m as usize - 1], &entete)?;
            for (l, j) in (haut + 1..).zip(etat.mois(m)) {
                let mut date = cellule.clone();
                if j.vacances.is_some() {
                    date = date.set_background_color(Color::RGB(GRIS_VACANCES));
                }
                if j.dimanche() || j.ferie.is_some() {
                    date = date.set_font_color(Color::RGB(ROUGE));
                }
                if j.ferie.is_some() {
                    date = date.set_bold();
                }
                f.write_with_format(l, c, date_cellule(j.date), &date)?;
                let mut poste = cellule.clone();
                let mut code = "";
                if let Some(t) = etat.travail(j.code.as_deref()) {
                    code = &t.code;
                    poste = poste.set_background_color(Color::RGB(rvb(t.couleur)));
                    if texte_clair_sur(t.couleur) {
                        poste = poste.set_font_color(Color::White);
                    }
                    if j.perso() {
                        poste = poste.set_bold();
                    }
                }
                f.write_with_format(l, c + 1, code, &poste)?;
            }
        }
        haut += 33;
    }

    // Légende puis mention, sous la grille.
    let gauche = base.clone().set_align(FormatAlign::Left);
    for (t, n) in etat.bilan().into_iter().filter(|(_, n)| *n > 0) {
        let mut fond = cellule.clone().set_background_color(Color::RGB(rvb(t.couleur)));
        if texte_clair_sur(t.couleur) {
            fond = fond.set_font_color(Color::White);
        }
        f.write_with_format(haut, 0, t.code.as_str(), &fond)?;
        f.write_with_format(haut, 1, format!("{} : {n} jours", t.libelle), &gauche)?;
        haut += 1;
    }
    f.write_with_format(haut, 0, mention(etat), &gauche.set_font_color(Color::Gray))?;

    f.set_paper_size(9); // A4
    if orientation == Orientation::Paysage {
        f.set_landscape();
    }
    f.set_print_fit_to_pages(1, 1);
    f.set_print_center_horizontally(true);
    f.set_margins(0.4, 0.4, 0.4, 0.4, 0.2, 0.2);
    f.set_screen_gridlines(false);
    classeur.save_to_buffer()
}
