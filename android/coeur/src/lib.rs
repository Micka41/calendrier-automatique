//! Lien entre l'application Android (Kotlin) et le cœur en Rust.
//!
//! Une seule fonction native : elle reçoit une demande en JSON et répond en
//! JSON, `{"ok": …}` ou `{"erreur": "…"}`.

use calendrier_auto::etat::{Etat, Renommages};
use calendrier_auto::stockage::Stockage;
use calendrier_auto::{calxml, maj, vacances};
use chrono::{Datelike, NaiveDate};
use serde::Deserialize;
use serde_json::{Value, json};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::Mutex;

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
enum Demande {
    /// À faire en premier : lit les fichiers de l'utilisateur.
    Ouvrir {
        dossier: PathBuf,
    },
    /// Entreprises, équipes, pays et derniers choix.
    Choix,
    /// Modifie seulement les choix présents.
    Choisir {
        entreprise: Option<String>,
        equipe: Option<String>,
        pays: Option<String>,
        zone: Option<String>,
        vacances: Option<bool>,
        maj: Option<bool>,
    },
    /// Tous les jours d'une année.
    Annee {
        annee: i32,
    },
    /// `code` absent : rétablir le cycle.
    Affecter {
        jours: Vec<NaiveDate>,
        code: Option<String>,
    },
    /// Postes entre deux dates, pour l'agenda du téléphone.
    Planning {
        debut: NaiveDate,
        fin: NaiveDate,
    },
    /// Répond `{"existe": nom}` sans rien faire si l'entreprise existe déjà.
    Importer {
        fichier: PathBuf,
        remplacer: bool,
    },
    Supprimer,
    /// Adresse d'une page des vacances scolaires.
    AdresseVacances {
        zone: String,
        annee: i32,
        decalage: usize,
    },
    /// Nombre de lignes d'une page, et total annoncé.
    PageVacances {
        corps: String,
    },
    VacancesRecues {
        zone: String,
        annee: i32,
        pages: Vec<String>,
    },
    AdresseMaj,
    ComparerMaj {
        corps: String,
    },
}

fn traiter(etat: &mut Option<Etat>, demande: &str) -> Result<Value, String> {
    let demande: Demande = serde_json::from_str(demande).map_err(|e| e.to_string())?;
    if let Demande::Ouvrir { dossier } = demande {
        *etat = Some(Etat::charger(Stockage::dans(dossier)?)?);
        return Ok(Value::Null);
    }
    let etat = etat.as_mut().ok_or("données non ouvertes")?;
    Ok(match demande {
        Demande::Ouvrir { .. } => unreachable!("traité plus haut"),
        Demande::Choix => choix(etat),
        Demande::Choisir { entreprise, equipe, pays, zone, vacances, maj } => {
            let r = &mut etat.reglages;
            for (champ, valeur) in [
                (&mut r.entreprise, entreprise),
                (&mut r.equipe, equipe),
                (&mut r.pays, pays),
                (&mut r.zone, zone),
            ] {
                if let Some(v) = valeur {
                    *champ = v;
                }
            }
            r.vacances = vacances.unwrap_or(r.vacances);
            r.maj = maj.unwrap_or(r.maj);
            etat.choix_modifies()?;
            Value::Null
        }
        Demande::Annee { annee: a } => {
            etat.changer_annee(a);
            annee(etat)
        }
        Demande::Affecter { jours, code } => {
            etat.affecter(jours, code.as_deref())?;
            Value::Null
        }
        Demande::Planning { debut, fin } => {
            let affichee = etat.annee();
            let mut postes = Vec::new();
            for a in debut.year()..=fin.year() {
                etat.changer_annee(a);
                for j in etat.jours().iter().filter(|j| (debut..=fin).contains(&j.date)) {
                    if let Some(t) = etat.travail(j.code.as_deref()) {
                        let titre = if t.libelle.is_empty() { &t.code } else { &t.libelle };
                        postes.push(json!({ "date": j.date, "titre": titre }));
                    }
                }
            }
            etat.changer_annee(affichee);
            json!(postes)
        }
        Demande::Importer { fichier, remplacer } => {
            let octets = std::fs::read(fichier).map_err(|e| e.to_string())?;
            let mut e = calxml::lire(&octets)?;
            // Même nom de fichier, donc même entreprise, malgré une casse différente.
            if !etat.nom_libre(&e.nom, None) {
                if !remplacer {
                    return Ok(json!({ "existe": e.nom }));
                }
                let ancienne = etat
                    .entreprises
                    .iter()
                    .find(|x| x.nom.to_lowercase() == e.nom.to_lowercase())
                    .map(|x| x.nom.clone());
                e.nom = ancienne.unwrap_or(e.nom);
            }
            etat.enregistrer(&e, &Renommages::default())?;
            json!({ "importe": e.nom })
        }
        Demande::Supprimer => {
            etat.supprimer_entreprise()?;
            Value::Null
        }
        Demande::AdresseVacances { zone, annee, decalage } => {
            json!(vacances::adresse(&zone, annee, decalage))
        }
        Demande::PageVacances { corps } => {
            let (_, lignes, total) = vacances::analyser(&corps)?;
            json!({ "lignes": lignes, "total": total })
        }
        Demande::VacancesRecues { zone, annee, pages } => {
            let mut periodes = Vec::new();
            for page in &pages {
                for p in vacances::analyser(page)?.0 {
                    if !periodes.contains(&p) {
                        periodes.push(p);
                    }
                }
            }
            etat.vacances_recues(&zone, annee, periodes)?;
            Value::Null
        }
        Demande::AdresseMaj => json!(maj::API),
        Demande::ComparerMaj { corps } => json!(maj::analyser(&corps, maj::ACTUELLE)?),
    })
}

fn choix(etat: &Etat) -> Value {
    let r = &etat.reglages;
    let entreprises: Vec<Value> = etat
        .entreprises
        .iter()
        .map(|e| {
            let equipes: Vec<&str> = e.equipes.iter().map(|q| q.libelle.as_str()).collect();
            json!({ "nom": e.nom, "equipes": equipes })
        })
        .collect();
    let pays: Vec<Value> =
        etat.pays.iter().map(|p| json!({ "nom": p.nom, "zones": p.zones })).collect();
    json!({
        "version": maj::ACTUELLE,
        "entreprises": entreprises,
        "entreprise": r.entreprise,
        "equipe": r.equipe,
        "pays_connus": pays,
        "pays": r.pays,
        "zone": r.zone,
        "vacances": r.vacances,
        "maj": r.maj,
    })
}

fn annee(etat: &Etat) -> Value {
    let jours: Vec<Value> = etat
        .jours()
        .iter()
        .map(|j| {
            json!({
                "code": etat.travail(j.code.as_deref()).map(|t| &t.code),
                "perso": j.perso(),
                "ferie": j.ferie,
                "vacances": j.vacances,
            })
        })
        .collect();
    let postes: Vec<Value> = etat
        .bilan()
        .into_iter()
        .map(|(t, n)| {
            json!({
                "code": t.code,
                "libelle": t.libelle,
                "couleur": t.couleur & 0x00FF_FFFF,
                "nombre": n,
            })
        })
        .collect();
    let a_charger = etat.vacances_a_actualiser().map(|(z, a)| json!({ "zone": z, "annee": a }));
    json!({ "annee": etat.annee(), "jours": jours, "postes": postes, "a_charger": a_charger })
}

static ETAT: Mutex<Option<Etat>> = Mutex::new(None);

/// Répond toujours, même si le cœur a paniqué.
pub fn repondre(demande: &str) -> String {
    let resultat = catch_unwind(AssertUnwindSafe(|| {
        // Un verrou « empoisonné » par une panique reste utilisable.
        let mut etat = ETAT.lock().unwrap_or_else(|e| e.into_inner());
        traiter(&mut etat, demande)
    }))
    .unwrap_or_else(|_| Err("erreur interne".into()));
    match resultat {
        Ok(v) => json!({ "ok": v }),
        Err(e) => json!({ "erreur": e }),
    }
    .to_string()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_mpicaud_calendrier_Coeur_appeler<'l>(
    mut env: jni::JNIEnv<'l>,
    _classe: jni::objects::JClass<'l>,
    demande: jni::objects::JString<'l>,
) -> jni::sys::jstring {
    let reponse = match env.get_string(&demande) {
        Ok(d) => repondre(&String::from(d)),
        Err(e) => json!({ "erreur": e.to_string() }).to_string(),
    };
    // Si la chaîne ne peut pas être créée, Java a déjà une exception en attente.
    env.new_string(reponse).map_or(std::ptr::null_mut(), |s| s.into_raw())
}
