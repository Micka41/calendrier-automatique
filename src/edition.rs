//! Saisie d'une entreprise : modèle de l'éditeur, sans interface.

use crate::calxml::COULEURS;
use crate::dates;
use crate::etat::{Etat, Renommages};
use crate::modele::{Entreprise, Equipe, Travail};
use chrono::Datelike;

pub const CYCLE_MAX: usize = 366;

#[derive(Clone, PartialEq)]
pub struct Poste {
    pub code: String,
    pub libelle: String,
    pub couleur: u32,
    ancien: Option<String>,
}

#[derive(Clone, PartialEq)]
pub struct EquipeEd {
    pub libelle: String,
    ancien: Option<String>,
    /// Indices dans `postes` : renommer un code ne casse pas le cycle.
    pub cycle: Vec<usize>,
}

#[derive(Clone, PartialEq)]
pub struct Contenu {
    pub nom: String,
    pub annee: i32,
    pub postes: Vec<Poste>,
    pub equipes: Vec<EquipeEd>,
}

pub struct Edition {
    ancien_nom: Option<String>,
    pub contenu: Contenu,
    initial: Contenu,
}

impl Edition {
    pub fn nouveau() -> Self {
        let postes = [("m", "Matin"), ("a", "Après-midi"), ("n", "Nuit"), ("r", "Repos")]
            .iter()
            .zip(COULEURS)
            .map(|((c, l), couleur)| Travail { code: (*c).into(), libelle: (*l).into(), couleur })
            .collect();
        let mut ed = Self::depuis(&Entreprise {
            nom: String::new(),
            annee: dates::aujourdhui().year(),
            travails: postes,
            equipes: Vec::new(),
        });
        ed.ancien_nom = None;
        for p in &mut ed.contenu.postes {
            p.ancien = None;
        }
        // Point de départ : matin en semaine, repos le week-end.
        let premier = dates::date(ed.contenu.annee, 1, 1);
        let semaine = premier.iter_days().take(7).map(dates::indice_semaine);
        let cycle = semaine.map(|j| if j < 5 { 0 } else { 3 }).collect();
        ed.contenu.equipes.push(EquipeEd { libelle: "Equipe A".into(), ancien: None, cycle });
        ed.initial = ed.contenu.clone();
        ed
    }

    pub fn depuis(e: &Entreprise) -> Self {
        let mut postes: Vec<Poste> = e
            .travails
            .iter()
            .map(|t| Poste {
                code: t.code.clone(),
                libelle: t.libelle.clone(),
                couleur: t.couleur,
                ancien: Some(t.code.clone()),
            })
            .collect();
        let mut equipes = Vec::new();
        for q in &e.equipes {
            let cycle = q
                .codes
                .iter()
                .map(|c| {
                    postes.iter().position(|p| p.code == *c).unwrap_or_else(|| {
                        // Code sans poste dans le fichier : on le rend visible.
                        postes.push(Poste {
                            code: c.clone(),
                            libelle: String::new(),
                            couleur: 0xFFFFFFFF,
                            ancien: Some(c.clone()),
                        });
                        postes.len() - 1
                    })
                })
                .collect();
            let libelle = q.libelle.clone();
            equipes.push(EquipeEd { ancien: Some(libelle.clone()), libelle, cycle });
        }
        let contenu = Contenu { nom: e.nom.clone(), annee: e.annee, postes, equipes };
        Self { ancien_nom: Some(e.nom.clone()), initial: contenu.clone(), contenu }
    }

    pub fn modifie(&self) -> bool {
        self.contenu != self.initial
    }

    /// Vérifie la saisie et construit l'entreprise.
    pub fn valider(&self, etat: &Etat) -> Result<(Entreprise, Renommages), String> {
        let c = &self.contenu;
        let nom = c.nom.trim();
        if nom.is_empty() {
            return Err("Donnez un nom à l'entreprise.".into());
        }
        if !etat.nom_libre(nom, self.ancien_nom.as_deref()) {
            return Err(format!("Une entreprise « {nom} » existe déjà."));
        }
        let doublon = |liste: Vec<&str>| {
            let mut vus = std::collections::BTreeSet::new();
            liste.into_iter().find(|x| !vus.insert(*x)).map(str::to_owned)
        };
        let codes: Vec<&str> = c.postes.iter().map(|p| p.code.trim()).collect();
        if codes.contains(&"") {
            return Err("Chaque poste doit avoir un code.".into());
        }
        if let Some(d) = doublon(codes) {
            return Err(format!("Le code « {d} » est utilisé par deux postes."));
        }
        if c.equipes.is_empty() {
            return Err("Ajoutez au moins une équipe.".into());
        }
        let noms: Vec<&str> = c.equipes.iter().map(|q| q.libelle.trim()).collect();
        if noms.contains(&"") {
            return Err("Chaque équipe doit avoir un nom.".into());
        }
        if let Some(d) = doublon(noms) {
            return Err(format!("Deux équipes s'appellent « {d} »."));
        }
        let travails = c.postes.iter().map(|p| Travail {
            code: p.code.trim().into(),
            libelle: p.libelle.trim().into(),
            couleur: p.couleur,
        });
        let equipes = c.equipes.iter().map(|q| Equipe {
            libelle: q.libelle.trim().into(),
            codes: q.cycle.iter().map(|&i| c.postes[i].code.trim().to_owned()).collect(),
        });
        let entreprise = Entreprise {
            nom: nom.into(),
            annee: c.annee,
            travails: travails.collect(),
            equipes: equipes.collect(),
        };
        let paires = |a: &Option<String>, b: &str| a.clone().map(|a| (a, b.trim().to_owned()));
        let renommages = Renommages {
            entreprise: self.ancien_nom.clone(),
            equipes: c.equipes.iter().filter_map(|q| paires(&q.ancien, &q.libelle)).collect(),
            codes: c.postes.iter().filter_map(|p| paires(&p.ancien, &p.code)).collect(),
        };
        Ok((entreprise, renommages))
    }

    pub fn titre(&self) -> String {
        match &self.ancien_nom {
            Some(n) => format!("Modifier « {n} »"),
            None => "Nouvelle entreprise".into(),
        }
    }

    // ------------------------------------------------------------ Postes

    pub fn poste_utilise(&self, i: usize) -> bool {
        self.contenu.equipes.iter().any(|q| q.cycle.contains(&i))
    }

    pub fn ajouter_poste(&mut self) {
        let couleur = COULEURS.get(self.contenu.postes.len()).copied().unwrap_or(0xFFFFD8A8);
        self.contenu.postes.push(Poste {
            code: String::new(),
            libelle: String::new(),
            couleur,
            ancien: None,
        });
    }

    /// Sans effet si le poste sert encore dans un cycle.
    pub fn supprimer_poste(&mut self, i: usize) {
        if self.poste_utilise(i) {
            return;
        }
        self.contenu.postes.remove(i);
        for q in &mut self.contenu.equipes {
            q.cycle.iter_mut().filter(|c| **c > i).for_each(|c| *c -= 1);
        }
    }

    // ----------------------------------------------------------- Équipes

    fn nom_equipe_libre(&self) -> String {
        let pris = |n: &String| self.contenu.equipes.iter().any(|q| q.libelle.trim() == n);
        ('A'..='Z')
            .map(|l| format!("Equipe {l}"))
            .find(|n| !pris(n))
            .unwrap_or_else(|| "Nouvelle équipe".into())
    }

    /// Ajoute une équipe toute au poste `poste` ; renvoie son indice.
    pub fn ajouter_equipe(&mut self, poste: usize) -> usize {
        let jours = self.contenu.equipes.last().map_or(7, |q| q.cycle.len());
        let equipe =
            EquipeEd { libelle: self.nom_equipe_libre(), ancien: None, cycle: vec![poste; jours] };
        self.contenu.equipes.push(equipe);
        self.contenu.equipes.len() - 1
    }

    /// Copie l'équipe `i` avec `retard` jours de retard ; renvoie l'indice de la copie.
    pub fn dupliquer_equipe(&mut self, i: usize, retard: usize) -> usize {
        let mut cycle = self.contenu.equipes[i].cycle.clone();
        let n = cycle.len();
        cycle.rotate_right(retard % n);
        let equipe = EquipeEd { libelle: self.nom_equipe_libre(), ancien: None, cycle };
        self.contenu.equipes.insert(i + 1, equipe);
        i + 1
    }

    /// Un caractère par poste, ou `None` si un code est vide ou plus long.
    fn codes_simples(&self) -> Option<Vec<char>> {
        let simple = |p: &Poste| {
            let mut c = p.code.chars();
            c.next().filter(|_| c.next().is_none())
        };
        self.contenu.postes.iter().map(simple).collect()
    }

    /// Cycle sous forme de texte (« mmaannrrrr »), si les codes s'y prêtent.
    pub fn texte_cycle(&self, i: usize) -> Option<String> {
        let codes = self.codes_simples()?;
        Some(self.contenu.equipes[i].cycle.iter().map(|&n| codes[n]).collect())
    }

    /// Remplace le cycle d'après un texte ; renvoie faux si un code est inconnu.
    pub fn lire_cycle(&mut self, i: usize, texte: &str) -> bool {
        let Some(codes) = self.codes_simples() else { return false };
        let utiles = texte.chars().filter(|c| !c.is_whitespace());
        let lu: Option<Vec<usize>> = utiles.map(|c| codes.iter().position(|x| *x == c)).collect();
        match lu {
            Some(c) if (1..=CYCLE_MAX).contains(&c.len()) => {
                self.contenu.equipes[i].cycle = c;
                true
            }
            _ => false,
        }
    }
}
