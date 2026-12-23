//! Jours fériés et vacances décrits par les fichiers `Pays/*.conf` (même
//! format XML que la version C#).

use crate::dates::{date, jours_dans_mois};
use crate::vacances::Periode;
use chrono::{Datelike, Days, NaiveDate, Weekday};
use roxmltree::Node;
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq)]
pub enum Calcul {
    Fixe {
        jour: u32,
        mois: u32,
    },
    /// Nombre de jours après le dimanche de Pâques.
    Paques(u64),
    /// N-ième jour de semaine du mois.
    RechercheJour {
        jour: Weekday,
        numero: u8,
        mois: u32,
    },
    /// Dernier jour de semaine strictement avant une date.
    JourAvant {
        jour: Weekday,
        quantieme: u32,
        mois: u32,
    },
}

#[derive(Clone, Debug)]
pub struct Regle {
    pub libelle: String,
    pub calcul: Calcul,
}

#[derive(Clone, Debug)]
pub struct Pays {
    pub nom: String,
    pub regles: Vec<Regle>,
    pub zones: Vec<String>,
    /// Vacances inscrites dans le fichier, avec leur zone (vide = toutes).
    vacances: Vec<(String, Periode)>,
    /// Vrai si les dates s'actualisent depuis data.education.gouv.fr.
    pub en_ligne: bool,
}

fn texte<'a>(n: Node<'a, '_>, nom: &str) -> Option<&'a str> {
    n.children().find(|c| c.has_tag_name(nom))?.text().map(str::trim)
}

fn nombre<T: std::str::FromStr>(n: Node, nom: &str) -> Option<T> {
    texte(n, nom)?.parse().ok()
}

fn date_fr(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s, "%d/%m/%Y").ok()
}

fn lire_calcul(f: Node) -> Option<Calcul> {
    if f.attribute("Type") == Some("Fixe") {
        return Some(Calcul::Fixe { jour: nombre(f, "JOUR")?, mois: nombre(f, "MOIS")? });
    }
    let jour_semaine = || texte(f, "JOUR")?.parse::<Weekday>().ok();
    match texte(f, "CALCUL")? {
        "LundiPaques" => Some(Calcul::Paques(1)),
        "JeudiAscension" => Some(Calcul::Paques(39)),
        "LundiPentecote" => Some(Calcul::Paques(50)),
        "RechercheJour" => Some(Calcul::RechercheJour {
            jour: jour_semaine()?,
            numero: nombre(f, "NUMERO")?,
            mois: nombre(f, "MOIS")?,
        }),
        "JourAvant" => Some(Calcul::JourAvant {
            jour: jour_semaine()?,
            quantieme: nombre(f, "NUMERO")?,
            mois: nombre(f, "MOIS")?,
        }),
        _ => None,
    }
}

impl Pays {
    pub fn lire(contenu: &str) -> Result<Pays, String> {
        let doc = roxmltree::Document::parse(contenu.trim_start_matches('\u{feff}'))
            .map_err(|e| format!("Fichier pays illisible : {e}"))?;
        let racine = doc.root_element();
        let mut pays = Pays {
            nom: racine.attribute("Pays").unwrap_or("Pays").to_owned(),
            regles: Vec::new(),
            zones: Vec::new(),
            vacances: Vec::new(),
            en_ligne: false,
        };
        for n in racine.descendants().filter(Node::is_element) {
            match n.tag_name().name() {
                "FERIE" => {
                    if let Some(calcul) = lire_calcul(n) {
                        let libelle = n.attribute("Libelle").unwrap_or_default().to_owned();
                        pays.regles.push(Regle { libelle, calcul });
                    }
                }
                "VACANCES_SCOLAIRE" => {
                    pays.en_ligne = n.attribute("Source") == Some("education.gouv.fr");
                }
                "ZONE" => pays.zones.extend(n.text().map(|z| z.trim().to_owned())),
                "VACANCES" => {
                    if let Some(debut) = texte(n, "DEBUT").and_then(date_fr) {
                        let periode = Periode {
                            libelle: n.attribute("Libelle").unwrap_or("Vacances").to_owned(),
                            debut,
                            fin: texte(n, "FIN").and_then(date_fr),
                        };
                        let zone = n.attribute("Filtre").unwrap_or_default().to_owned();
                        // Une période à cheval sur deux années peut être répétée.
                        if !pays.vacances.iter().any(|(z, p)| *z == zone && *p == periode) {
                            pays.vacances.push((zone, periode));
                        }
                    }
                }
                _ => {}
            }
        }
        Ok(pays)
    }

    pub fn vacances_embarquees(&self, zone: &str) -> Vec<Periode> {
        self.vacances
            .iter()
            .filter(|(z, _)| z.is_empty() || z == zone)
            .map(|(_, p)| p.clone())
            .collect()
    }

    pub fn jours_feries(&self, annee: i32) -> BTreeMap<NaiveDate, String> {
        let mut res: BTreeMap<NaiveDate, String> = BTreeMap::new();
        for r in &self.regles {
            if let Some(d) = r.calcul.date(annee) {
                res.entry(d)
                    .and_modify(|l| *l = format!("{l}, {}", r.libelle))
                    .or_insert_with(|| r.libelle.clone());
            }
        }
        res
    }
}

impl Calcul {
    pub fn date(&self, annee: i32) -> Option<NaiveDate> {
        match *self {
            Calcul::Fixe { jour, mois } => NaiveDate::from_ymd_opt(annee, mois, jour),
            Calcul::Paques(n) => Some(paques(annee) + Days::new(n)),
            Calcul::RechercheJour { jour, numero, mois } => {
                NaiveDate::from_weekday_of_month_opt(annee, mois, jour, numero)
            }
            Calcul::JourAvant { jour, quantieme, mois } => {
                let limite = NaiveDate::from_ymd_opt(annee, mois, quantieme)?;
                (1..=7).map(|n| limite - Days::new(n)).find(|d| d.weekday() == jour)
            }
        }
    }
}

/// Dimanche de Pâques, même algorithme que les versions Delphi et C#.
pub fn paques(annee: i32) -> NaiveDate {
    let g = annee % 19;
    let c = annee / 100;
    let c4 = c / 4;
    let e = (8 * c + 13) / 25;
    let h = (19 * g + c - c4 - e + 15) % 30;
    let k = h / 28;
    let p = 29 / (h + 1);
    let q = (21 - g) / 11;
    let i = (k * p * q - 1) * k + h;
    let b = annee / 4 + annee;
    let j = (b + i + 2 + c4 - c) % 7;
    let r = (28 + i - j) as u32;
    let mars = jours_dans_mois(annee, 3);
    if r > mars { date(annee, 4, r - mars) } else { date(annee, 3, r) }
}
