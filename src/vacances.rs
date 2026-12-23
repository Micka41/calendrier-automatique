//! Vacances scolaires : open data de l'Éducation nationale, complété par les
//! dates embarquées dans le fichier pays.

use chrono::{DateTime, Datelike, Days, NaiveDate, TimeDelta, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Période de vacances, bornes incluses. `fin` absent = reprise non publiée.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Periode {
    pub libelle: String,
    pub debut: NaiveDate,
    pub fin: Option<NaiveDate>,
}

impl Periode {
    fn chevauche(&self, autre: &Periode) -> bool {
        let fin = self.fin.unwrap_or(self.debut);
        let autre_fin = autre.fin.unwrap_or(autre.debut);
        self.debut <= autre_fin && autre.debut <= fin
    }
}

const URL: &str = "https://data.education.gouv.fr/api/explore/v2.1/catalog/datasets/fr-en-calendrier-scolaire/records";
const PAGE: usize = 100;

#[derive(Deserialize)]
struct Reponse {
    total_count: usize,
    results: Vec<Ligne>,
}

#[derive(Deserialize)]
struct Ligne {
    description: Option<String>,
    population: Option<String>,
    start_date: Option<String>,
    end_date: Option<String>,
}

/// L'API publie des instants : minuit à Paris, soit 22 h ou 23 h UTC la
/// veille. Ajouter 12 h redonne le bon jour civil été comme hiver. Une date
/// simple (AAAA-MM-JJ) est aussi acceptée.
fn jour_civil(s: &str) -> Option<NaiveDate> {
    if let Ok(d) = DateTime::parse_from_rfc3339(s) {
        return Some((d.with_timezone(&Utc) + TimeDelta::hours(12)).date_naive());
    }
    s.get(..10)?.parse().ok()
}

/// Analyse une page de résultats : (périodes, nombre de lignes, total).
pub fn analyser(corps: &str) -> Result<(Vec<Periode>, usize, usize), String> {
    let r: Reponse =
        serde_json::from_str(corps).map_err(|e| format!("réponse inattendue du serveur ({e})"))?;
    let mut res: Vec<Periode> = Vec::new();
    for l in &r.results {
        // Le calendrier des enseignants diffère de celui des élèves.
        if l.population.as_deref().is_some_and(|p| p.to_lowercase().starts_with("enseignant")) {
            continue;
        }
        let Some(debut) = l.start_date.as_deref().and_then(jour_civil) else { continue };
        let fin = l
            .end_date
            .as_deref()
            .and_then(jour_civil)
            .map(|reprise| reprise - Days::new(1))
            .filter(|f| *f >= debut);
        let libelle = l.description.as_deref().unwrap_or("Vacances scolaires");
        // « Début des Vacances d'Été » : ligne publiée sans date de reprise.
        let libelle = libelle.strip_prefix("Début des ").unwrap_or(libelle).to_owned();
        let p = Periode { libelle, debut, fin };
        // Une ligne par académie : on ne garde qu'un exemplaire.
        if !res.contains(&p) {
            res.push(p);
        }
    }
    Ok((res, r.results.len(), r.total_count))
}

/// Adresse d'une page de résultats, à partir de la ligne `decalage`.
pub fn adresse(zone: &str, annee: i32, decalage: usize) -> String {
    adresse_depuis(URL, zone, annee, decalage)
}

fn adresse_depuis(url: &str, zone: &str, annee: i32, decalage: usize) -> String {
    let zone = encoder(&format!("zones:{zone}"));
    let filtre =
        encoder(&format!("end_date >= \"{annee}-01-01\" and start_date <= \"{annee}-12-31\""));
    format!("{url}?refine={zone}&where={filtre}&order_by=start_date&limit={PAGE}&offset={decalage}")
}

/// Encodage des paramètres d'une adresse (RFC 3986).
fn encoder(texte: &str) -> String {
    let mut s = String::new();
    for o in texte.bytes() {
        if o.is_ascii_alphanumeric() || b"-._~".contains(&o) {
            s.push(o.into());
        } else {
            s.push_str(&format!("%{o:02X}"));
        }
    }
    s
}

/// Télécharge les vacances d'une zone qui touchent une année civile.
#[cfg(not(target_os = "android"))]
pub fn telecharger(zone: &str, annee: i32) -> Result<Vec<Periode>, String> {
    telecharger_depuis(URL, zone, annee)
}

/// Même chose depuis une autre adresse (tests).
#[cfg(not(target_os = "android"))]
pub fn telecharger_depuis(url: &str, zone: &str, annee: i32) -> Result<Vec<Periode>, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(20)))
        .build()
        .into();
    let mut res: Vec<Periode> = Vec::new();
    let mut lus = 0;
    loop {
        let corps = agent
            .get(adresse_depuis(url, zone, annee, lus))
            .call()
            .and_then(|mut r| r.body_mut().read_to_string())
            .map_err(|e| e.to_string())?;
        let (periodes, lignes, total) = analyser(&corps)?;
        for p in periodes {
            if !res.contains(&p) {
                res.push(p);
            }
        }
        lus += lignes;
        if lignes == 0 || lus >= total {
            return Ok(res);
        }
    }
}

/// Les dates en ligne font foi ; les dates embarquées comblent les manques.
pub fn fusionner(en_ligne: &[Periode], embarquees: &[Periode]) -> Vec<Periode> {
    let mut res: Vec<Periode> = en_ligne.iter().filter(|p| p.fin.is_some()).cloned().collect();
    for source in [embarquees, en_ligne] {
        for p in source {
            if !res.iter().any(|r| r.chevauche(p)) {
                res.push(p.clone());
            }
        }
    }
    res
}

/// Libellé des vacances de chaque jour d'une année.
pub fn par_jour(periodes: &[Periode], annee: i32) -> BTreeMap<NaiveDate, String> {
    let mut res = BTreeMap::new();
    for p in periodes {
        let (fin, libelle) = match p.fin {
            Some(f) => (f, p.libelle.clone()),
            // Seul l'été est publié sans date de reprise : on s'arrête fin août.
            None => (
                NaiveDate::from_ymd_opt(p.debut.year(), 8, 31).unwrap_or(p.debut).max(p.debut),
                format!("{} (reprise non publiée)", p.libelle),
            ),
        };
        for d in p.debut.iter_days().take_while(|d| *d <= fin) {
            if d.year() == annee {
                res.entry(d).or_insert_with(|| libelle.clone());
            }
        }
    }
    res
}
