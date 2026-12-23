//! Fichiers de l'utilisateur : `Entreprises/*.cal`, `Pays/*.conf` (facultatif),
//! `reglages.json`, `perso.json` et le cache des vacances.

use crate::calxml;
use crate::feries::Pays;
use crate::modele::Entreprise;
use crate::vacances::Periode;
use chrono::NaiveDate;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

macro_rules! calendriers {
    ($($nom:literal),*) => {
        [$(include_bytes!(concat!("../assets/entreprises/", $nom, ".cal")).as_slice()),*]
    };
}

/// Calendriers livrés avec les versions Delphi et C#.
pub const CALENDRIERS_ORIGINE: [&[u8]; 11] = calendriers!(
    "affinity",
    "avery-dennison-lux",
    "cascades",
    "cereol-trituration",
    "harry-s",
    "ina-roulement",
    "kimberly-clark",
    "lacaillasse",
    "pyrex",
    "thomson",
    "valeo"
);

const PAYS_ORIGINE: [&str; 2] =
    [include_str!("../assets/pays/france.conf"), include_str!("../assets/pays/quebec.conf")];

/// Jours modifiés à la main : entreprise -> équipe -> date -> code.
pub type Perso = BTreeMap<String, BTreeMap<String, BTreeMap<NaiveDate, String>>>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Vue {
    #[default]
    EnLigne,
    DeuxRangs,
    Mois,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Reglages {
    /// Les calendriers d'origine ont déjà été copiés une fois.
    pub initialise: bool,
    pub entreprise: String,
    pub equipe: String,
    pub pays: String,
    pub zone: String,
    pub vacances: bool,
    pub titre_annee: bool,
    pub panneau: bool,
    /// Chercher une nouvelle version au démarrage.
    pub maj: bool,
    pub vue: Vue,
}

impl Default for Reglages {
    fn default() -> Self {
        Self {
            initialise: false,
            entreprise: String::new(),
            equipe: String::new(),
            pays: "France".into(),
            zone: String::new(),
            vacances: true,
            titre_annee: true,
            panneau: true,
            maj: true,
            vue: Vue::default(),
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct CacheVacances {
    pub telecharge_le: NaiveDate,
    pub periodes: Vec<Periode>,
}

/// Écrit via un fichier temporaire : une coupure ne laisse pas de fichier tronqué.
pub fn ecrire_fichier(chemin: &Path, contenu: &[u8]) -> io::Result<()> {
    let temporaire = chemin.with_extension("tmp");
    fs::write(&temporaire, contenu)?;
    fs::rename(&temporaire, chemin)
}

/// Nom de fichier accepté par Linux et par Windows.
pub fn nom_sur(nom: &str) -> String {
    let propre: String = nom
        .trim()
        .chars()
        .map(|c| if c.is_control() || r#"\/:*?"<>|"#.contains(c) { '_' } else { c })
        .collect();
    let propre = propre.trim_end_matches(['.', ' ']);
    if propre.is_empty() { "Sans nom".into() } else { propre.into() }
}

pub struct Stockage {
    base: PathBuf,
}

impl Stockage {
    /// Dossier standard, ou celui de `CALENDRIER_AUTO_DOSSIER` s'il est défini.
    pub fn ouvrir() -> Result<Self, String> {
        let base = match std::env::var_os("CALENDRIER_AUTO_DOSSIER") {
            Some(d) => PathBuf::from(d),
            None => directories::ProjectDirs::from("fr", "mpicaud", "calendrier-auto")
                .ok_or("dossier utilisateur introuvable")?
                .data_dir()
                .to_path_buf(),
        };
        Self::dans(base)
    }

    pub fn dans(base: PathBuf) -> Result<Self, String> {
        let s = Self { base };
        fs::create_dir_all(s.dossier_entreprises())
            .map_err(|e| format!("impossible de créer {} : {e}", s.base.display()))?;
        Ok(s)
    }

    pub fn dossier(&self) -> &Path {
        &self.base
    }

    fn dossier_entreprises(&self) -> PathBuf {
        self.base.join("Entreprises")
    }

    /// Lit un JSON ; un fichier illisible est mis de côté plutôt qu'écrasé.
    fn lire_json<T: DeserializeOwned>(&self, nom: &str) -> Option<T> {
        let chemin = self.base.join(nom);
        let texte = fs::read_to_string(&chemin).ok()?;
        match serde_json::from_str(&texte) {
            Ok(v) => Some(v),
            Err(_) => {
                let _ = fs::rename(&chemin, chemin.with_extension("json.illisible"));
                None
            }
        }
    }

    fn ecrire_json<T: Serialize>(&self, nom: &str, valeur: &T) -> Result<(), String> {
        let texte = serde_json::to_vec_pretty(valeur).map_err(|e| e.to_string())?;
        ecrire_fichier(&self.base.join(nom), &texte).map_err(|e| format!("{nom} : {e}"))
    }

    pub fn reglages(&self) -> Reglages {
        self.lire_json("reglages.json").unwrap_or_default()
    }

    pub fn ecrire_reglages(&self, r: &Reglages) -> Result<(), String> {
        self.ecrire_json("reglages.json", r)
    }

    pub fn perso(&self) -> Perso {
        self.lire_json("perso.json").unwrap_or_default()
    }

    pub fn ecrire_perso(&self, p: &Perso) -> Result<(), String> {
        self.ecrire_json("perso.json", p)
    }

    fn nom_cache(zone: &str, annee: i32) -> String {
        format!("vacances {} {annee}.json", nom_sur(zone))
    }

    pub fn cache_vacances(&self, zone: &str, annee: i32) -> Option<CacheVacances> {
        self.lire_json(&Self::nom_cache(zone, annee))
    }

    pub fn ecrire_cache(&self, zone: &str, annee: i32, c: &CacheVacances) -> Result<(), String> {
        self.ecrire_json(&Self::nom_cache(zone, annee), c)
    }

    /// Pays embarqués, puis ceux du dossier `Pays` (qui remplacent les
    /// premiers à nom égal).
    pub fn pays(&self) -> Vec<Pays> {
        let mut res: Vec<Pays> = PAYS_ORIGINE.iter().filter_map(|s| Pays::lire(s).ok()).collect();
        for f in fichiers(&self.base.join("Pays"), "conf") {
            if let Some(p) = fs::read_to_string(f).ok().and_then(|s| Pays::lire(&s).ok()) {
                res.retain(|x| x.nom != p.nom);
                res.push(p);
            }
        }
        res
    }

    pub fn entreprises(&self) -> Vec<Entreprise> {
        let mut res: Vec<Entreprise> = Vec::new();
        for f in fichiers(&self.dossier_entreprises(), "cal") {
            // Un fichier illisible ne doit pas empêcher l'application de démarrer.
            if let Some(e) = fs::read(f).ok().and_then(|o| calxml::lire(&o).ok())
                && !res.iter().any(|x| x.nom == e.nom)
            {
                res.push(e);
            }
        }
        res.sort_by_key(|e| e.nom.to_lowercase());
        res
    }

    fn fichier_entreprise(&self, nom: &str) -> PathBuf {
        self.dossier_entreprises().join(format!("{}.cal", nom_sur(nom)))
    }

    pub fn ecrire_entreprise(&self, e: &Entreprise) -> Result<(), String> {
        ecrire_fichier(&self.fichier_entreprise(&e.nom), calxml::ecrire(e).as_bytes())
            .map_err(|err| format!("{} : {err}", e.nom))
    }

    pub fn supprimer_entreprise(&self, nom: &str) -> Result<(), String> {
        match fs::remove_file(self.fichier_entreprise(nom)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(format!("{nom} : {e}")),
            _ => Ok(()),
        }
    }

    /// Tente les 11 calendriers même si l'un échoue, et renvoie la première erreur.
    pub fn restaurer_calendriers(&self) -> Result<(), String> {
        let essais = CALENDRIERS_ORIGINE.map(|o| self.ecrire_entreprise(&calxml::lire(o)?));
        essais.into_iter().find(Result::is_err).unwrap_or(Ok(()))
    }
}

fn fichiers(dossier: &Path, extension: &str) -> Vec<PathBuf> {
    let Ok(liste) = fs::read_dir(dossier) else { return Vec::new() };
    let mut res: Vec<PathBuf> = liste
        .filter_map(|f| Some(f.ok()?.path()))
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case(extension)))
        .collect();
    res.sort();
    res
}
