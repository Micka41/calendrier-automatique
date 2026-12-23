//! État de l'application, indépendant de l'interface (partagé avec la ligne
//! de commande et les tests).

use crate::dates::{self, ANNEE_MAX, ANNEE_MIN};
use crate::feries::Pays;
use crate::modele::{Entreprise, Equipe, Travail, code_du_jour};
use crate::stockage::{CacheVacances, Perso, Reglages, Stockage};
use crate::vacances::{self, Periode};
use chrono::{Datelike, NaiveDate};
use std::collections::BTreeMap;

/// Tout ce qu'il faut pour afficher un jour.
#[derive(Clone, Debug)]
pub struct Jour {
    pub date: NaiveDate,
    /// Code affiché : jour perso s'il existe, sinon cycle.
    pub code: Option<String>,
    pub code_cycle: Option<String>,
    pub ferie: Option<String>,
    pub vacances: Option<String>,
}

impl Jour {
    pub fn perso(&self) -> bool {
        self.code != self.code_cycle
    }

    pub fn dimanche(&self) -> bool {
        dates::indice_semaine(self.date) == 6
    }
}

/// Renommages faits dans l'éditeur, à reporter sur les jours perso.
#[derive(Clone, Debug, Default)]
pub struct Renommages {
    pub entreprise: Option<String>,
    /// (ancien libellé, nouveau libellé)
    pub equipes: Vec<(String, String)>,
    /// (ancien code, nouveau code)
    pub codes: Vec<(String, String)>,
}

pub struct Etat {
    pub stockage: Stockage,
    pub reglages: Reglages,
    pub entreprises: Vec<Entreprise>,
    pub pays: Vec<Pays>,
    annee: i32,
    perso: Perso,
    en_ligne: Vec<Periode>,
    jours: Vec<Jour>,
}

impl Etat {
    pub fn charger(stockage: Stockage) -> Result<Self, String> {
        let mut reglages = stockage.reglages();
        if !reglages.initialise {
            // Ne pas écraser des fichiers existants si seuls les réglages ont disparu.
            if stockage.entreprises().is_empty() {
                let r = stockage.restaurer_calendriers();
                // Un fichier refusé par le disque n'empêche pas d'utiliser les autres.
                if stockage.entreprises().is_empty() {
                    r?;
                }
            }
            reglages.initialise = true;
            stockage.ecrire_reglages(&reglages)?;
        }
        let mut e = Self {
            entreprises: stockage.entreprises(),
            pays: stockage.pays(),
            perso: stockage.perso(),
            annee: dates::aujourdhui().year(),
            en_ligne: Vec::new(),
            jours: Vec::new(),
            stockage,
            reglages,
        };
        // Sans droit d'écriture, l'entreprise garde simplement son ancien nom.
        let _ = e.renommer_pyrex();
        e.valider_choix();
        e.lire_cache();
        e.recalculer();
        Ok(e)
    }

    /// « Arc International Cookware » s'appelle « Pyrex » depuis la version 2026.12.2.
    fn renommer_pyrex(&mut self) -> Result<(), String> {
        const ANCIEN: &str = "Arc International Cookware";
        const NOUVEAU: &str = "Pyrex";
        let Some(mut e) = self.entreprises.iter().find(|e| e.nom == ANCIEN).cloned() else {
            return Ok(());
        };
        if !self.nom_libre(NOUVEAU, None) {
            return Ok(());
        }
        let choix = (self.reglages.entreprise.clone(), self.reglages.equipe.clone());
        e.nom = NOUVEAU.into();
        let r = Renommages { entreprise: Some(ANCIEN.into()), ..Default::default() };
        self.enregistrer(&e, &r)?;
        if choix.0 != ANCIEN {
            // `enregistrer` affiche l'entreprise renommée : revenir à celle choisie.
            (self.reglages.entreprise, self.reglages.equipe) = choix;
            self.choix_modifies()?;
        }
        Ok(())
    }

    // ------------------------------------------------------------ Lecture

    pub fn annee(&self) -> i32 {
        self.annee
    }

    pub fn jours(&self) -> &[Jour] {
        &self.jours
    }

    /// Jours d'un mois (1 à 12) de l'année affichée.
    pub fn mois(&self, mois: u32) -> &[Jour] {
        let debut = dates::date(self.annee, mois, 1).ordinal0() as usize;
        &self.jours[debut..debut + dates::jours_dans_mois(self.annee, mois) as usize]
    }

    pub fn jour(&self, d: NaiveDate) -> Option<&Jour> {
        if d.year() == self.annee { self.jours.get(d.ordinal0() as usize) } else { None }
    }

    pub fn entreprise(&self) -> Option<&Entreprise> {
        self.entreprises.iter().find(|e| e.nom == self.reglages.entreprise)
    }

    pub fn equipe(&self) -> Option<&Equipe> {
        self.entreprise()?.equipe(&self.reglages.equipe)
    }

    pub fn travail(&self, code: Option<&str>) -> Option<&Travail> {
        self.entreprise()?.travail(code?)
    }

    pub fn pays_choisi(&self) -> Option<&Pays> {
        self.pays.iter().find(|p| p.nom == self.reglages.pays)
    }

    /// Titre « Entreprise - Équipe » des exports.
    pub fn titre(&self) -> String {
        format!("{} - {}", self.reglages.entreprise, self.reglages.equipe)
    }

    /// Nombre de jours de l'année pour chaque poste.
    pub fn bilan(&self) -> Vec<(&Travail, usize)> {
        let compte =
            |t: &Travail| self.jours.iter().filter(|j| j.code.as_deref() == Some(&t.code)).count();
        self.entreprise()
            .map_or(Vec::new(), |e| e.travails.iter().map(|t| (t, compte(t))).collect())
    }

    // -------------------------------------------------------------- Choix

    /// Remplace les choix devenus invalides par le premier disponible.
    fn valider_choix(&mut self) {
        if self.entreprise().is_none() {
            self.reglages.entreprise =
                self.entreprises.first().map_or(String::new(), |e| e.nom.clone());
        }
        if self.equipe().is_none() {
            self.reglages.equipe = self
                .entreprise()
                .and_then(|e| e.equipes.first())
                .map_or(String::new(), |q| q.libelle.clone());
        }
        if self.pays_choisi().is_none() {
            self.reglages.pays = self.pays.first().map_or(String::new(), |p| p.nom.clone());
        }
        let zones = self.pays_choisi().map_or(&[][..], |p| &p.zones);
        if !zones.is_empty() && !zones.contains(&self.reglages.zone) {
            self.reglages.zone = zones[0].clone();
        }
    }

    /// Recalcule l'année d'après `reglages`, sans rien enregistrer.
    pub fn appliquer_choix(&mut self) {
        self.valider_choix();
        self.lire_cache();
        self.recalculer();
    }

    /// À appeler après toute modification de `reglages` par l'utilisateur.
    pub fn choix_modifies(&mut self) -> Result<(), String> {
        self.appliquer_choix();
        self.stockage.ecrire_reglages(&self.reglages)
    }

    pub fn changer_annee(&mut self, annee: i32) {
        let annee = annee.clamp(ANNEE_MIN, ANNEE_MAX);
        if annee != self.annee {
            self.annee = annee;
            self.lire_cache();
            self.recalculer();
        }
    }

    // ----------------------------------------------------------- Vacances

    /// Zone à afficher, si les vacances sont demandées et existent pour ce pays.
    pub fn zone_active(&self) -> Option<&str> {
        let p = self.pays_choisi()?;
        (self.reglages.vacances && !p.zones.is_empty()).then_some(self.reglages.zone.as_str())
    }

    fn lire_cache(&mut self) {
        self.en_ligne = match self.zone_active() {
            Some(z) if self.pays_choisi().is_some_and(|p| p.en_ligne) => {
                self.stockage.cache_vacances(z, self.annee).map_or(Vec::new(), |c| c.periodes)
            }
            _ => Vec::new(),
        };
    }

    /// (zone, année) à télécharger : jamais fait, ou plus vieux que 30 jours.
    pub fn vacances_a_actualiser(&self) -> Option<(String, i32)> {
        let zone = self.zone_active()?;
        // Les données publiées commencent en 2017 et ne vont pas loin dans le futur.
        let actuel = dates::aujourdhui();
        if !self.pays_choisi()?.en_ligne || !(2017..=actuel.year() + 3).contains(&self.annee) {
            return None;
        }
        let frais = self
            .stockage
            .cache_vacances(zone, self.annee)
            .is_some_and(|c| (actuel - c.telecharge_le).num_days() < 30);
        (!frais).then(|| (zone.to_owned(), self.annee))
    }

    pub fn vacances_recues(
        &mut self,
        zone: &str,
        annee: i32,
        periodes: Vec<Periode>,
    ) -> Result<(), String> {
        let cache = CacheVacances { telecharge_le: dates::aujourdhui(), periodes };
        self.stockage.ecrire_cache(zone, annee, &cache)?;
        self.lire_cache();
        self.recalculer();
        Ok(())
    }

    // ------------------------------------------------------------- Calcul

    fn perso_courant(&self) -> Option<&BTreeMap<NaiveDate, String>> {
        self.perso.get(&self.reglages.entreprise)?.get(&self.reglages.equipe)
    }

    fn recalculer(&mut self) {
        let pays = self.pays_choisi();
        let feries = pays.map(|p| p.jours_feries(self.annee)).unwrap_or_default();
        let vacances = match (pays, self.zone_active()) {
            (Some(p), Some(z)) => {
                let toutes = vacances::fusionner(&self.en_ligne, &p.vacances_embarquees(z));
                vacances::par_jour(&toutes, self.annee)
            }
            _ => BTreeMap::new(),
        };
        let choix = self.entreprise().zip(self.equipe());
        let perso = self.perso_courant();
        let jours = dates::date(self.annee, 1, 1)
            .iter_days()
            .take_while(|d| d.year() == self.annee)
            .map(|date| {
                let code_cycle =
                    choix.and_then(|(e, q)| code_du_jour(e, q, date)).map(str::to_owned);
                let code = perso
                    .and_then(|p| p.get(&date))
                    // Un poste supprimé depuis ne doit pas masquer le cycle.
                    .filter(|c| choix.is_some_and(|(e, _)| e.travail(c).is_some()))
                    .cloned()
                    .or_else(|| code_cycle.clone());
                Jour {
                    date,
                    code,
                    code_cycle,
                    ferie: feries.get(&date).cloned(),
                    vacances: vacances.get(&date).cloned(),
                }
            })
            .collect();
        self.jours = jours;
    }

    // -------------------------------------------------------- Jours perso

    /// Affecte un poste à des jours ; `None` rétablit le cycle.
    pub fn affecter(
        &mut self,
        jours: impl IntoIterator<Item = NaiveDate>,
        code: Option<&str>,
    ) -> Result<(), String> {
        let Some((e, q)) = self.entreprise().zip(self.equipe()) else { return Ok(()) };
        let changements: Vec<(NaiveDate, Option<String>)> = jours
            .into_iter()
            .map(|d| (d, code.filter(|c| code_du_jour(e, q, d) != Some(c)).map(str::to_owned)))
            .collect();
        let equipes = self.perso.entry(self.reglages.entreprise.clone()).or_default();
        let table = equipes.entry(self.reglages.equipe.clone()).or_default();
        for (d, c) in changements {
            match c {
                Some(c) => table.insert(d, c),
                None => table.remove(&d),
            };
        }
        self.nettoyer_perso();
        self.recalculer();
        self.stockage.ecrire_perso(&self.perso)
    }

    fn nettoyer_perso(&mut self) {
        for equipes in self.perso.values_mut() {
            equipes.retain(|_, jours| !jours.is_empty());
        }
        self.perso.retain(|_, equipes| !equipes.is_empty());
    }

    // -------------------------------------------------------- Entreprises

    /// Vrai si `nom` ne désigne aucune entreprise autre que `sauf`.
    pub fn nom_libre(&self, nom: &str, sauf: Option<&str>) -> bool {
        let cle = |n: &str| crate::stockage::nom_sur(n).to_lowercase();
        !self.entreprises.iter().any(|e| Some(e.nom.as_str()) != sauf && cle(&e.nom) == cle(nom))
    }

    fn recharger(&mut self) -> Result<(), String> {
        self.entreprises = self.stockage.entreprises();
        self.choix_modifies()
    }

    /// Enregistre et affiche une entreprise.
    pub fn enregistrer(&mut self, e: &Entreprise, r: &Renommages) -> Result<(), String> {
        self.stockage.ecrire_entreprise(e)?;
        if let Some(ancien) = r.entreprise.as_deref().filter(|a| *a != e.nom) {
            // Sous Windows, « ACME » et « Acme » sont le même fichier.
            let cle = |n: &str| crate::stockage::nom_sur(n).to_lowercase();
            if cle(ancien) != cle(&e.nom) || !cfg!(windows) {
                self.stockage.supprimer_entreprise(ancien)?;
            }
        }
        let ancien_nom = r.entreprise.as_deref().unwrap_or(&e.nom);
        if let Some(equipes) = self.perso.remove(ancien_nom) {
            let nouveau = |liste: &[(String, String)], n: String| {
                liste.iter().find(|(a, _)| *a == n).map_or(n, |(_, b)| b.clone())
            };
            let equipes = equipes
                .into_iter()
                .map(|(q, jours)| {
                    let jours = jours.into_iter().map(|(d, c)| (d, nouveau(&r.codes, c))).collect();
                    (nouveau(&r.equipes, q), jours)
                })
                .collect();
            self.perso.insert(e.nom.clone(), equipes);
            self.stockage.ecrire_perso(&self.perso)?;
        }
        let equipe =
            r.equipes.iter().find(|(a, _)| *a == self.reglages.equipe).map(|(_, b)| b.clone());
        if let Some(q) = equipe {
            self.reglages.equipe = q;
        }
        self.reglages.entreprise = e.nom.clone();
        self.recharger()
    }

    pub fn supprimer_entreprise(&mut self) -> Result<(), String> {
        let nom = self.reglages.entreprise.clone();
        self.stockage.supprimer_entreprise(&nom)?;
        if self.perso.remove(&nom).is_some() {
            self.stockage.ecrire_perso(&self.perso)?;
        }
        self.recharger()
    }

    pub fn restaurer_calendriers(&mut self) -> Result<(), String> {
        self.stockage.restaurer_calendriers()?;
        self.recharger()
    }
}
