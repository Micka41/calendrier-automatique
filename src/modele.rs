//! Modèle repris de la version C# : `Travail`, `Equipe`, `Calendrier_Automatique`.

use crate::dates::date;
use chrono::NaiveDate;

/// Un poste : code affiché dans la grille, libellé, couleur 0xAARRGGBB.
#[derive(Clone, Debug, PartialEq)]
pub struct Travail {
    pub code: String,
    pub libelle: String,
    pub couleur: u32,
}

/// Une équipe et son cycle : un code par jour.
#[derive(Clone, Debug, PartialEq)]
pub struct Equipe {
    pub libelle: String,
    pub codes: Vec<String>,
}

/// Une entreprise = un fichier `.cal`. Le cycle de chaque équipe commence le
/// 1er janvier de `annee`.
#[derive(Clone, Debug, PartialEq)]
pub struct Entreprise {
    pub nom: String,
    pub annee: i32,
    pub travails: Vec<Travail>,
    pub equipes: Vec<Equipe>,
}

impl Entreprise {
    pub fn travail(&self, code: &str) -> Option<&Travail> {
        self.travails.iter().find(|t| t.code == code)
    }

    pub fn equipe(&self, libelle: &str) -> Option<&Equipe> {
        self.equipes.iter().find(|e| e.libelle == libelle)
    }
}

/// Position d'une date dans un cycle de `longueur` jours. Équivaut à la
/// rotation de `CalculerTravail()` en C#, et reste juste avant l'année de
/// référence.
pub fn position_cycle(annee_reference: i32, longueur: usize, d: NaiveDate) -> usize {
    let ecart = (d - date(annee_reference, 1, 1)).num_days();
    ecart.rem_euclid(longueur as i64) as usize
}

pub fn code_du_jour<'a>(e: &Entreprise, equipe: &'a Equipe, d: NaiveDate) -> Option<&'a str> {
    if equipe.codes.is_empty() {
        return None;
    }
    Some(&equipe.codes[position_cycle(e.annee, equipe.codes.len(), d)])
}

/// Noir ou blanc, selon la luminosité du fond.
pub fn texte_clair_sur(couleur: u32) -> bool {
    let [_, r, v, b] = couleur.to_be_bytes();
    let luminosite = 0.299 * r as f32 + 0.587 * v as f32 + 0.114 * b as f32;
    luminosite < 140.0
}
