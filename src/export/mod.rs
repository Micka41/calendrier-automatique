//! Exports de l'année affichée : PDF, Excel, HTML, agenda.

mod html;
mod ics;
mod pdf;
mod xlsx;

use crate::etat::Etat;
use crate::stockage::{ecrire_fichier, nom_sur};
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Format {
    Pdf,
    Excel,
    Html,
    Agenda,
}

impl Format {
    pub fn extension(self) -> &'static str {
        match self {
            Format::Pdf => "pdf",
            Format::Excel => "xlsx",
            Format::Html => "html",
            Format::Agenda => "ics",
        }
    }

    pub fn nom(self) -> &'static str {
        match self {
            Format::Pdf => "PDF",
            Format::Excel => "Excel",
            Format::Html => "HTML",
            Format::Agenda => "iCalendar",
        }
    }

    pub fn depuis(chemin: &Path) -> Option<Format> {
        let e = chemin.extension()?.to_str()?.to_lowercase();
        [Format::Pdf, Format::Excel, Format::Html, Format::Agenda]
            .into_iter()
            .find(|f| f.extension() == e)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Orientation {
    /// 12 mois côte à côte.
    #[default]
    Paysage,
    /// Deux rangées de 6 mois.
    Portrait,
}

impl Orientation {
    /// Numéros des mois de chaque rangée.
    fn rangees(self) -> &'static [std::ops::RangeInclusive<u32>] {
        match self {
            Orientation::Paysage => &[1..=12],
            Orientation::Portrait => &[1..=6, 7..=12],
        }
    }
}

pub fn nom_propose(etat: &Etat, format: Format) -> String {
    let nom = format!("Calendrier {} {}", etat.annee(), etat.titre());
    format!("{}.{}", nom_sur(&nom), format.extension())
}

pub fn ecrire(etat: &Etat, f: Format, o: Orientation, chemin: &Path) -> Result<(), String> {
    let contenu = match f {
        Format::Pdf => pdf::construire(etat, o),
        Format::Excel => xlsx::construire(etat, o)?,
        Format::Html => html::construire(etat, o).into_bytes(),
        Format::Agenda => ics::agenda(&etat.titre(), &ics::evenements(etat)).into_bytes(),
    };
    enregistrer(chemin, &contenu)
}

/// Agenda de plusieurs années ; la dernière reste affichée.
pub fn ecrire_agenda(
    etat: &mut Etat,
    annees: std::ops::RangeInclusive<i32>,
    chemin: &Path,
) -> Result<(), String> {
    let mut evenements = String::new();
    for a in annees {
        etat.changer_annee(a);
        evenements.push_str(&ics::evenements(etat));
    }
    enregistrer(chemin, ics::agenda(&etat.titre(), &evenements).as_bytes())
}

fn enregistrer(chemin: &Path, contenu: &[u8]) -> Result<(), String> {
    ecrire_fichier(chemin, contenu).map_err(|e| format!("{} : {e}", chemin.display()))
}

/// Mention de bas de page : zone des vacances et pays des jours fériés.
pub fn mention(etat: &Etat) -> String {
    let mut m = format!("Calendrier Automatique - jours fériés : {}", etat.reglages.pays);
    if let Some(z) = etat.zone_active() {
        m.push_str(&format!(" - vacances scolaires en gris : {z}"));
    }
    m
}

fn rvb(couleur: u32) -> u32 {
    couleur & 0x00FF_FFFF
}

/// Gris des vacances et rouge des dimanches et fériés, comme en C#.
const GRIS_VACANCES: u32 = 0xD3D3D3;
const ROUGE: u32 = 0xD00000;
