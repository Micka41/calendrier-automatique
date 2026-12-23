//! Libellés français et petites aides sur les dates.

use chrono::{Datelike, Days, Local, NaiveDate};

pub const MOIS: [&str; 12] = [
    "Janvier",
    "Février",
    "Mars",
    "Avril",
    "Mai",
    "Juin",
    "Juillet",
    "Août",
    "Septembre",
    "Octobre",
    "Novembre",
    "Décembre",
];
/// Lundi en premier, comme `Weekday::num_days_from_monday`.
pub const JOURS: [&str; 7] = ["lun", "mar", "mer", "jeu", "ven", "sam", "dim"];
const JOURS_LONGS: [&str; 7] =
    ["Lundi", "Mardi", "Mercredi", "Jeudi", "Vendredi", "Samedi", "Dimanche"];

pub const ANNEE_MIN: i32 = 1900;
pub const ANNEE_MAX: i32 = 2200;

pub fn aujourdhui() -> NaiveDate {
    Local::now().date_naive()
}

/// Date valide par construction (l'appelant garantit l'année et le mois).
pub fn date(annee: i32, mois: u32, jour: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(annee, mois, jour).expect("date valide")
}

pub fn jours_dans_mois(annee: i32, mois: u32) -> u32 {
    let suivant = if mois == 12 { date(annee + 1, 1, 1) } else { date(annee, mois + 1, 1) };
    (suivant - date(annee, mois, 1)).num_days() as u32
}

pub fn lendemain(d: NaiveDate) -> NaiveDate {
    d + Days::new(1)
}

pub fn indice_semaine(d: NaiveDate) -> usize {
    d.weekday().num_days_from_monday() as usize
}

/// « mar 22 »
pub fn date_cellule(d: NaiveDate) -> String {
    format!("{} {:02}", JOURS[indice_semaine(d)], d.day())
}

/// « Mardi 22 décembre 2026 »
pub fn date_longue(d: NaiveDate) -> String {
    let jour = if d.day() == 1 { "1er".to_owned() } else { d.day().to_string() };
    format!(
        "{} {} {} {}",
        JOURS_LONGS[indice_semaine(d)],
        jour,
        MOIS[d.month0() as usize].to_lowercase(),
        d.year()
    )
}
