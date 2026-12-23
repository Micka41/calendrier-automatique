//! Ligne de commande : liste des calendriers et export sans interface.

use crate::dates::ANNEE_MAX;
use crate::etat::Etat;
use crate::export::{self, Format, Orientation};
use crate::stockage::Stockage;
use std::path::PathBuf;

pub const AIDE: &str = "\
Calendrier Automatique - calendrier de travail posté

Utilisation :
  calendrier-auto                      ouvre l'application
  calendrier-auto liste                affiche les entreprises et leurs équipes
  calendrier-auto export [options] FICHIER.(pdf|xlsx|html|ics)

Options d'export (par défaut : derniers choix faits dans l'application) :
  -e, --entreprise NOM     entreprise
  -q, --equipe NOM         équipe
  -a, --annee AAAA         année (par défaut : année en cours, et la suivante
                           aussi pour un agenda .ics)
  -z, --zone ZONE          zone des vacances scolaires, ex. \"Zone B\"
      --sans-vacances      n'affiche pas les vacances scolaires
      --portrait           deux rangées de 6 mois (par défaut : paysage)
";

pub fn executer(args: &[String]) -> Result<String, String> {
    match args[0].as_str() {
        "-h" | "--help" | "aide" => Ok(AIDE.into()),
        "-V" | "--version" => Ok(format!("calendrier-auto {}\n", env!("CARGO_PKG_VERSION"))),
        "liste" => {
            let etat = Etat::charger(Stockage::ouvrir()?)?;
            let mut s = String::new();
            for e in &etat.entreprises {
                s.push_str(&format!("{} (référence {})\n", e.nom, e.annee));
                for q in &e.equipes {
                    s.push_str(&format!("  - {} : cycle de {} jours\n", q.libelle, q.codes.len()));
                }
            }
            Ok(s)
        }
        "export" => exporter(&args[1..]),
        autre => Err(format!("commande inconnue : {autre}\n\n{AIDE}")),
    }
}

fn exporter(args: &[String]) -> Result<String, String> {
    let mut etat = Etat::charger(Stockage::ouvrir()?)?;
    let mut orientation = Orientation::Paysage;
    let mut fichier = None;
    let mut equipe = None;
    let mut annee_choisie = false;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut valeur = || it.next().cloned().ok_or(format!("valeur manquante après {a}"));
        match a.as_str() {
            "-e" | "--entreprise" => {
                let v = valeur()?;
                let connue = etat.entreprises.iter().any(|e| e.nom == v);
                etat.reglages.entreprise =
                    connue.then_some(v.clone()).ok_or(format!("entreprise inconnue : {v}"))?;
            }
            "-q" | "--equipe" => equipe = Some(valeur()?),
            "-a" | "--annee" => {
                let v = valeur()?;
                annee_choisie = true;
                etat.changer_annee(v.parse().map_err(|_| format!("année invalide : {v}"))?);
            }
            "-z" | "--zone" => {
                let v = valeur()?;
                let connue = etat.pays_choisi().is_some_and(|p| p.zones.contains(&v));
                etat.reglages.zone =
                    connue.then_some(v.clone()).ok_or(format!("zone inconnue : {v}"))?;
                etat.reglages.vacances = true;
            }
            "--sans-vacances" => etat.reglages.vacances = false,
            "--portrait" => orientation = Orientation::Portrait,
            _ if a.starts_with('-') => return Err(format!("option inconnue : {a}\n\n{AIDE}")),
            _ => fichier = Some(PathBuf::from(a)),
        }
    }
    if let Some(q) = equipe {
        etat.reglages.equipe = q;
        if etat.equipe().is_none() {
            return Err(format!("équipe inconnue : {}", etat.reglages.equipe));
        }
    }
    let fichier = fichier.ok_or("nom du fichier à créer manquant")?;
    let format =
        Format::depuis(&fichier).ok_or("extension attendue : .pdf, .xlsx, .html ou .ics")?;
    // Sans enregistrer : un export ne change pas les choix de l'application.
    etat.appliquer_choix();
    let annee = etat.annee();
    if format == Format::Agenda && !annee_choisie {
        // Pour un abonnement mis à jour chaque jour : en décembre, janvier doit y être.
        let fin = (annee + 1).min(ANNEE_MAX);
        export::ecrire_agenda(&mut etat, annee..=fin, &fichier)?;
        return Ok(format!("{} : {} {annee}-{fin}\n", fichier.display(), etat.titre()));
    }
    export::ecrire(&etat, format, orientation, &fichier)?;
    Ok(format!("{} : {} {annee}\n", fichier.display(), etat.titre()))
}
