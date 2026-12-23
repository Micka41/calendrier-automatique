//! Lecture et écriture des fichiers `.cal`.

use crate::modele::{Entreprise, Equipe, Travail};
use roxmltree::Node;
use std::fmt::Write;

/// Couleurs historiques : matin, après-midi, nuit, repos, autre.
pub const COULEURS: [u32; 5] = [0xFFFDCCCD, 0xFFFEFFCF, 0xFFCFFFFF, 0xFFFFFFFF, 0xFFCEFFCF];

/// UTF-8 (version C#) ou Windows-1252 / ISO-8859-1 (version Delphi).
fn decoder(octets: &[u8]) -> String {
    match std::str::from_utf8(octets) {
        Ok(s) => s.trim_start_matches('\u{feff}').to_owned(),
        Err(_) => octets.iter().map(|&o| o as char).collect(),
    }
}

fn enfants<'a, 'i>(n: Node<'a, 'i>, nom: &'static str) -> impl Iterator<Item = Node<'a, 'i>> {
    n.children().filter(move |c| c.has_tag_name(nom))
}

fn texte(n: Node, nom: &'static str) -> String {
    enfants(n, nom).next().map(contenu).unwrap_or_default()
}

fn contenu(n: Node) -> String {
    n.text().unwrap_or_default().trim().to_owned()
}

/// Lit un `.cal`, au format C# comme au format Delphi.
pub fn lire(octets: &[u8]) -> Result<Entreprise, String> {
    let source = decoder(octets);
    let doc = roxmltree::Document::parse(&source)
        .map_err(|e| format!("ce fichier n'est pas un calendrier .cal ({e})"))?;
    let racine = doc.root_element();
    let mut e = Entreprise {
        nom: texte(racine, "Entreprise"),
        annee: texte(racine, "Annee").parse().unwrap_or(0),
        travails: Vec::new(),
        equipes: Vec::new(),
    };
    match racine.tag_name().name() {
        "Calendrier_Automatique" => lire_csharp(racine, &mut e),
        "CalendrierAutomatique" => lire_delphi(racine, &mut e),
        _ => return Err("ce fichier n'est pas un calendrier .cal".into()),
    }
    if e.nom.is_empty() {
        return Err("le nom de l'entreprise est absent".into());
    }
    if !(crate::dates::ANNEE_MIN..=crate::dates::ANNEE_MAX).contains(&e.annee) {
        return Err(format!("année de référence invalide ({})", e.annee));
    }
    Ok(e)
}

fn lire_csharp(racine: Node, e: &mut Entreprise) {
    for t in enfants(racine, "ListeTravail").flat_map(|l| enfants(l, "Travail")) {
        // Color.ToArgb() : entier signé sur 32 bits.
        let couleur = texte(t, "Couleur").parse::<i32>().unwrap_or(-1) as u32;
        e.travails.push(Travail { code: texte(t, "Code"), libelle: texte(t, "Libelle"), couleur });
    }
    for q in enfants(racine, "ListeEquipe").flat_map(|l| enfants(l, "Equipe")) {
        let codes = enfants(q, "Codes").flat_map(|c| enfants(c, "string")).map(contenu).collect();
        e.equipes.push(Equipe { libelle: texte(q, "Libelle"), codes });
    }
}

fn lire_delphi(racine: Node, e: &mut Entreprise) {
    let elements = |n: Node| -> Vec<(String, String)> {
        n.children()
            .filter(Node::is_element)
            .map(|c| (c.tag_name().name().to_owned(), contenu(c)))
            .collect()
    };
    if let Some(jours) = enfants(racine, "Jour").next() {
        let mut libelle = String::new();
        for (nom, valeur) in elements(jours) {
            if nom.ends_with("Lib") {
                libelle = valeur;
            } else if !valeur.is_empty() {
                let couleur = COULEURS.get(e.travails.len()).copied().unwrap_or(0xFFFFFFFF);
                let libelle = std::mem::take(&mut libelle);
                e.travails.push(Travail { code: valeur, libelle, couleur });
            }
        }
    }
    for q in racine.children().filter(|n| {
        let nom = n.tag_name().name();
        nom.starts_with("Equipe")
    }) {
        let mut equipe = Equipe { libelle: String::new(), codes: Vec::new() };
        for (nom, valeur) in elements(q) {
            if nom == "Nom" {
                equipe.libelle = valeur;
            } else {
                equipe.codes.push(valeur);
            }
        }
        e.equipes.push(equipe);
    }
}

pub fn echapper(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Écrit un `.cal` relisible par la version C# (XmlSerializer).
pub fn ecrire(e: &Entreprise) -> String {
    let mut s = String::from("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n");
    s.push_str("<Calendrier_Automatique xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xmlns:xsd=\"http://www.w3.org/2001/XMLSchema\">\n");
    let _ = writeln!(s, "  <Entreprise>{}</Entreprise>", echapper(&e.nom));
    let _ = writeln!(s, "  <Annee>{}</Annee>\n  <ListeTravail>", e.annee);
    for t in &e.travails {
        let _ = writeln!(
            s,
            "    <Travail>\n      <Code>{}</Code>\n      <Libelle>{}</Libelle>\n      <Couleur>{}</Couleur>\n    </Travail>",
            echapper(&t.code),
            echapper(&t.libelle),
            t.couleur as i32
        );
    }
    s.push_str("  </ListeTravail>\n  <ListeEquipe>\n");
    for q in &e.equipes {
        let _ = writeln!(
            s,
            "    <Equipe>\n      <Libelle>{}</Libelle>\n      <Codes>",
            echapper(&q.libelle)
        );
        for c in &q.codes {
            let _ = writeln!(s, "        <string>{}</string>", echapper(c));
        }
        s.push_str("      </Codes>\n    </Equipe>\n");
    }
    s.push_str("  </ListeEquipe>\n</Calendrier_Automatique>\n");
    s
}
