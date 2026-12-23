//! Les valeurs attendues des cycles viennent d'un portage de l'algorithme C#
//! d'origine (`Calendar.CalculerTravail`).

use calendrier_auto::calxml;
use calendrier_auto::dates::{date, date_longue, jours_dans_mois};
use calendrier_auto::edition::Edition;
use calendrier_auto::etat::{Etat, Renommages};
use calendrier_auto::export::{self, Format, Orientation};
use calendrier_auto::feries::{Pays, paques};
use calendrier_auto::maj;
use calendrier_auto::modele::{Entreprise, Equipe, code_du_jour};
use calendrier_auto::stockage::{CALENDRIERS_ORIGINE, Stockage};
use calendrier_auto::vacances::{Periode, analyser, fusionner, par_jour, telecharger_depuis};
use chrono::Datelike;
use std::path::PathBuf;

fn origine(nom: &str) -> Entreprise {
    CALENDRIERS_ORIGINE.iter().map(|o| calxml::lire(o).unwrap()).find(|e| e.nom == nom).unwrap()
}

fn novembre_2026(e: &Entreprise, q: &Equipe) -> String {
    (1..=30).map(|j| code_du_jour(e, q, date(2026, 11, j)).unwrap()).collect()
}

fn dossier_vide(nom: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("calendrier-auto-{nom}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

/// Algorithme C# d'origine : rotation de la liste, puis lecture jour par jour.
fn annee_csharp(e: &Entreprise, q: &Equipe, annee: i32) -> Vec<String> {
    let nb = (date(annee, 1, 1) - date(e.annee, 1, 1)).num_days() as f64;
    let n = q.codes.len();
    let rotation = (nb / n as f64).fract();
    let mut liste = q.codes.clone();
    liste.rotate_left((n as f64 * rotation).round() as usize % n);
    let jours = date(annee, 1, 1).iter_days().take_while(|d| d.year() == annee);
    jours.enumerate().map(|(i, _)| liste[i % n].clone()).collect()
}

#[test]
fn cycles_identiques_au_csharp() {
    let e = origine("Kimberly-Clark");
    assert_eq!((e.annee, e.equipes.len(), e.equipes[0].codes.len()), (2002, 5, 35));
    assert_eq!(novembre_2026(&e, &e.equipes[0]), "rrrmmaanrrrrmmannrrrrmaannrrrm");
    let e = origine("Thomson");
    assert_eq!(
        novembre_2026(&e, e.equipe("Equipe jaune").unwrap()),
        "rmmannrrrrmaannrrrmmaannrrrmma"
    );
    let e = origine("Valeo");
    assert_eq!(novembre_2026(&e, &e.equipes[1]), "rmmmmmrraaaaarrmmmmmrraaaaarrm");

    // Toutes les équipes de tous les calendriers, sur 30 ans.
    for o in CALENDRIERS_ORIGINE {
        let e = calxml::lire(o).unwrap();
        for q in &e.equipes {
            for annee in e.annee..e.annee + 30 {
                let jours = date(annee, 1, 1).iter_days().take_while(|d| d.year() == annee);
                let calcule: Vec<_> =
                    jours.map(|d| code_du_jour(&e, q, d).unwrap().to_owned()).collect();
                assert_eq!(calcule, annee_csharp(&e, q, annee), "{} {} {annee}", e.nom, q.libelle);
            }
        }
    }
}

#[test]
fn cycle_avant_l_annee_de_reference() {
    let codes = ["a", "b", "c"].map(String::from).to_vec();
    let q = Equipe { libelle: "A".into(), codes };
    let e = Entreprise { nom: "x".into(), annee: 2020, travails: vec![], equipes: vec![] };
    assert_eq!(code_du_jour(&e, &q, date(2019, 12, 31)), Some("c"));
    assert_eq!(code_du_jour(&e, &q, date(2019, 12, 30)), Some("b"));
}

#[test]
fn fichiers_cal() {
    // Tous les codes des cycles correspondent à un poste ; aller-retour exact.
    for o in CALENDRIERS_ORIGINE {
        let e = calxml::lire(o).unwrap();
        for q in &e.equipes {
            assert!(q.codes.iter().all(|c| e.travail(c).is_some()), "{} {}", e.nom, q.libelle);
        }
        assert_eq!(calxml::lire(calxml::ecrire(&e).as_bytes()).unwrap(), e);
    }
    let mut e = origine("Cascades");
    assert_eq!(e.travails[0].couleur, 0xFFFDCCCD);
    e.nom = "Dupont & Fils <test>".into();
    let xml = calxml::ecrire(&e);
    assert!(xml.contains("<Couleur>-144179</Couleur>"));
    assert_eq!(calxml::lire(xml.as_bytes()).unwrap().nom, e.nom);
    assert!(calxml::lire(b"<autre/>").is_err());
    assert!(calxml::lire(b"pas du xml").is_err());
}

#[test]
fn format_delphi() {
    let delphi = calxml::lire(include_bytes!("fixtures/valeo_delphi.cal")).unwrap();
    // Le fichier Delphi (ISO-8859-1) et sa conversion C# décrivent la même chose.
    assert_eq!(delphi, origine("Valeo"));
    assert_eq!(delphi.travails[1].libelle, "Après-Midi");
}

#[test]
fn feries() {
    for (a, m, j) in [(2024, 3, 31), (2025, 4, 20), (2026, 4, 5), (2027, 3, 28), (2038, 4, 25)] {
        assert_eq!(paques(a), date(a, m, j));
    }
    let france = Pays::lire(include_str!("../assets/pays/france.conf")).unwrap();
    let f = france.jours_feries(2026);
    assert_eq!(f.len(), 11);
    assert_eq!(f[&date(2026, 5, 14)], "Jeudi de l'Ascension");
    assert_eq!(f[&date(2026, 5, 25)], "Lundi de Pentecôte");
    // 1er mai 2008 : Fête du travail et Ascension le même jour.
    let f = france.jours_feries(2008);
    assert_eq!(f.len(), 10);
    assert_eq!(f[&date(2008, 5, 1)], "Fête du travail, Jeudi de l'Ascension");
    let quebec = Pays::lire(include_str!("../assets/pays/quebec.conf")).unwrap();
    let f = quebec.jours_feries(2026);
    assert_eq!(f.len(), 8);
    assert!(f.contains_key(&date(2026, 5, 18)) && f.contains_key(&date(2026, 9, 7)));
    assert!(f.contains_key(&date(2026, 10, 12)) && f.contains_key(&date(2026, 6, 24)));
}

#[test]
fn vacances_embarquees() {
    let france = Pays::lire(include_str!("../assets/pays/france.conf")).unwrap();
    assert_eq!(france.zones, ["Zone A", "Zone B", "Zone C"]);
    for z in &france.zones {
        let p = france.vacances_embarquees(z);
        assert_eq!(p.len(), 18, "{z}");
        for v in &p {
            // Hors été et ponts, les vacances vont d'un samedi à la veille de la reprise.
            let Some(fin) = v.fin else { continue };
            assert!(v.debut < fin, "{v:?}");
            if v.libelle != "Pont de l'Ascension" {
                assert_eq!(v.debut.weekday(), chrono::Weekday::Sat, "{v:?}");
            }
        }
    }
    let b = par_jour(&france.vacances_embarquees("Zone B"), 2027);
    assert_eq!(b[&date(2027, 1, 3)], "Vacances de Noël");
    assert!(!b.contains_key(&date(2027, 1, 4)));
    assert!(b.contains_key(&date(2027, 2, 20)) && !b.contains_key(&date(2027, 2, 19)));
    let b = par_jour(&france.vacances_embarquees("Zone B"), 2028);
    assert!(b[&date(2028, 7, 5)].contains("reprise non publiée"));
    assert!(!b.contains_key(&date(2028, 7, 4)) && !b.contains_key(&date(2028, 9, 1)));
}

#[test]
fn vacances_en_ligne() {
    let corps = r#"{"total_count": 5, "results": [
      {"description": "Vacances de la Toussaint", "population": "-", "start_date": "2026-10-16T22:00:00+00:00", "end_date": "2026-11-01T23:00:00+00:00", "location": "Lille"},
      {"description": "Vacances de la Toussaint", "population": "-", "start_date": "2026-10-16T22:00:00+00:00", "end_date": "2026-11-01T23:00:00+00:00", "location": "Nantes"},
      {"description": "Vacances de Noël", "population": "Élèves", "start_date": "2026-12-19", "end_date": "2027-01-04"},
      {"description": "Vacances d'Été", "population": "Enseignants", "start_date": "2026-07-04T22:00:00+00:00", "end_date": "2026-08-30T22:00:00+00:00"},
      {"description": "Début des Vacances d'Été", "population": "-", "start_date": "2027-07-02T22:00:00+00:00", "end_date": "2027-07-02T22:00:00+00:00"}]}"#;
    let (p, lignes, total) = analyser(corps).unwrap();
    assert_eq!((p.len(), lignes, total), (3, 5, 5));
    assert_eq!((p[0].debut, p[0].fin), (date(2026, 10, 17), Some(date(2026, 11, 1))));
    assert_eq!((p[1].debut, p[1].fin), (date(2026, 12, 19), Some(date(2027, 1, 3))));
    assert_eq!((p[2].libelle.as_str(), p[2].fin), ("Vacances d'Été", None));
    assert!(analyser("<html>").is_err());

    // L'été sans reprise est complété par la date embarquée ; le reste vient du serveur.
    let ete = Periode {
        libelle: "Vacances d'été".into(),
        debut: date(2027, 7, 3),
        fin: Some(date(2027, 9, 1)),
    };
    let f = fusionner(&p, std::slice::from_ref(&ete));
    assert_eq!(f.len(), 3);
    assert!(f.contains(&ete) && !f.contains(&p[2]));
    assert_eq!(fusionner(&p, &[]).len(), 3);
}

/// Petit serveur HTTP : deux pages de résultats, puis une erreur 500.
#[test]
fn telechargement_pagine() {
    use std::io::{BufRead, BufReader, Write};
    let serveur = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/records", serveur.local_addr().unwrap());
    let fil = std::thread::spawn(move || {
        let mut demandes = Vec::new();
        for i in 0..3 {
            let (mut c, _) = serveur.accept().unwrap();
            let lignes = BufReader::new(c.try_clone().unwrap()).lines().map(Result::unwrap);
            demandes.push(lignes.take_while(|l| !l.is_empty()).next().unwrap());
            let mois = i + 2;
            let corps = format!(
                r#"{{"total_count": 2, "results": [{{"description": "V{i}", "population": "-",
                "start_date": "2027-0{mois}-05T23:00:00+00:00", "end_date": "2027-0{mois}-20T23:00:00+00:00"}}]}}"#
            );
            let statut = if i < 2 { "200 OK" } else { "500 Erreur" };
            let taille = corps.len();
            write!(
                c,
                "HTTP/1.1 {statut}\r\nContent-Length: {taille}\r\nConnection: close\r\n\r\n{corps}"
            )
            .unwrap();
        }
        demandes
    });
    let p = telecharger_depuis(&url, "Zone B", 2027).unwrap();
    assert_eq!(p.len(), 2);
    assert_eq!((p[0].debut, p[0].fin), (date(2027, 2, 6), Some(date(2027, 2, 20))));
    assert!(telecharger_depuis(&url, "Zone B", 2027).is_err());
    let demandes = fil.join().unwrap();
    assert!(demandes[0].contains("refine=zones%3AZone%20B"), "{}", demandes[0]);
    assert!(demandes[0].contains("offset=0") && demandes[1].contains("offset=1"));
    println!("{}", demandes[0]);
}

#[test]
fn jours_perso_et_renommages() {
    let d = dossier_vide("perso");
    let mut etat = Etat::charger(Stockage::dans(d.clone()).unwrap()).unwrap();
    assert_eq!(etat.entreprises.len(), 11);
    etat.changer_annee(2026);
    etat.reglages.entreprise = "Valeo".into();
    etat.reglages.equipe = "Equipe B".into();
    etat.choix_modifies().unwrap();

    let jour = date(2026, 11, 10);
    etat.affecter([jour, date(2026, 11, 7)], Some("r")).unwrap();
    assert!(etat.jour(jour).unwrap().perso());
    // Le 7 est déjà en repos dans le cycle : rien à retenir.
    assert!(!etat.jour(date(2026, 11, 7)).unwrap().perso());

    // Renommer l'entreprise, l'équipe et le code conserve le jour perso.
    let mut e = etat.entreprise().unwrap().clone();
    e.nom = "Valeo Blois".into();
    e.equipes[1].libelle = "Bleue".into();
    e.travails.iter_mut().filter(|t| t.code == "r").for_each(|t| t.code = "R".into());
    for q in &mut e.equipes {
        q.codes.iter_mut().filter(|c| *c == "r").for_each(|c| *c = "R".into());
    }
    let r = Renommages {
        entreprise: Some("Valeo".into()),
        equipes: vec![("Equipe B".into(), "Bleue".into())],
        codes: vec![("r".into(), "R".into())],
    };
    etat.enregistrer(&e, &r).unwrap();
    assert_eq!(etat.titre(), "Valeo Blois - Bleue");

    // Tout est relu à l'identique après redémarrage.
    let mut etat = Etat::charger(Stockage::dans(d.clone()).unwrap()).unwrap();
    etat.changer_annee(2026);
    assert_eq!(etat.entreprises.len(), 11);
    assert_eq!(etat.titre(), "Valeo Blois - Bleue");
    let j = etat.jour(jour).unwrap();
    assert_eq!((j.code.as_deref(), j.code_cycle.as_deref()), (Some("R"), Some("a")));

    etat.affecter([jour], None).unwrap();
    assert!(!etat.jour(jour).unwrap().perso());
    assert_eq!(etat.bilan().iter().map(|(_, n)| n).sum::<usize>(), 365);
    etat.supprimer_entreprise().unwrap();
    assert_eq!(etat.entreprises.len(), 10);
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn arc_devient_pyrex() {
    let ancien = "Arc International Cookware";
    // L'entreprise renommée est affichée, puis une autre l'est.
    for choisie in [ancien, "Valeo"] {
        let d = dossier_vide("pyrex");
        let s = Stockage::dans(d.clone()).unwrap();
        s.restaurer_calendriers().unwrap();
        s.supprimer_entreprise("Pyrex").unwrap();
        let mut arc = origine("Pyrex");
        arc.nom = ancien.into();
        s.ecrire_entreprise(&arc).unwrap();
        let equipe = |e: &Entreprise| e.equipes.last().unwrap().libelle.clone();
        let q = equipe(&if choisie == ancien { arc.clone() } else { origine(choisie) });
        let mut r = s.reglages();
        (r.initialise, r.entreprise, r.equipe) = (true, choisie.into(), q.clone());
        s.ecrire_reglages(&r).unwrap();
        let jour = date(2026, 12, 25);
        let jours = [(jour, "r".to_owned())].into();
        s.ecrire_perso(&[(ancien.to_owned(), [(equipe(&arc), jours)].into())].into()).unwrap();

        // Le second démarrage ne doit plus rien changer.
        for _ in 0..2 {
            let etat = Etat::charger(Stockage::dans(d.clone()).unwrap()).unwrap();
            assert_eq!(etat.entreprises.len(), CALENDRIERS_ORIGINE.len());
            assert!(!etat.entreprises.iter().any(|e| e.nom == ancien));
            let attendue = if choisie == ancien { "Pyrex" } else { choisie };
            assert_eq!((etat.reglages.entreprise.as_str(), &etat.reglages.equipe), (attendue, &q));
            assert_eq!(etat.stockage.perso()["Pyrex"][&equipe(&arc)][&jour], "r");
            assert_eq!(etat.stockage.perso().len(), 1);
        }
        std::fs::remove_dir_all(d).unwrap();
    }
}

#[test]
fn edition_d_une_entreprise() {
    let d = dossier_vide("edition");
    let etat = Etat::charger(Stockage::dans(d.clone()).unwrap()).unwrap();

    // Sans modification, l'éditeur rend exactement l'entreprise d'origine.
    for e in &etat.entreprises {
        let ed = Edition::depuis(e);
        assert!(!ed.modifie());
        assert_eq!(&ed.valider(&etat).unwrap().0, e);
    }

    let mut ed = Edition::nouveau();
    assert!(ed.valider(&etat).is_err()); // sans nom
    ed.contenu.nom = "valeo".into();
    assert!(ed.valider(&etat).unwrap_err().contains("existe déjà"));
    ed.contenu.nom = "Nouvelle".into();
    assert!(ed.lire_cycle(0, "mmaa nnrrrr"));
    assert!(!ed.lire_cycle(0, "mmx"));
    assert_eq!(ed.texte_cycle(0).unwrap(), "mmaannrrrr");
    let copie = ed.dupliquer_equipe(0, 12);
    assert_eq!(ed.texte_cycle(copie).unwrap(), "rrmmaannrr");
    assert_eq!(ed.contenu.equipes[copie].libelle, "Equipe B");

    // Un poste utilisé ne se supprime pas ; un poste libre, si.
    ed.supprimer_poste(0);
    assert_eq!(ed.contenu.postes.len(), 4);
    ed.ajouter_poste();
    assert!(ed.valider(&etat).is_err()); // poste sans code
    ed.supprimer_poste(4);
    // Renommer un code suit dans les cycles.
    ed.contenu.postes[0].code = "J".into();
    let (e, _) = ed.valider(&etat).unwrap();
    assert_eq!(e.equipes[0].codes.concat(), "JJaannrrrr");
    ed.contenu.postes[1].code = "J".into();
    assert!(ed.valider(&etat).unwrap_err().contains("deux postes"));
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn recherche_de_mise_a_jour() {
    use std::io::{BufRead, BufReader, Write};
    let essai = |statut: &str, corps: &str| {
        let serveur = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/latest", serveur.local_addr().unwrap());
        let reponse = format!(
            "HTTP/1.1 {statut}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{corps}",
            corps.len()
        );
        let fil = std::thread::spawn(move || {
            let (mut c, _) = serveur.accept().unwrap();
            let lignes = BufReader::new(c.try_clone().unwrap()).lines().map(Result::unwrap);
            let demande: Vec<String> = lignes.take_while(|l| !l.is_empty()).collect();
            c.write_all(reponse.as_bytes()).unwrap();
            demande.join("\n").to_lowercase()
        });
        let r = maj::chercher_depuis(&url, "2026.12.9");
        // GitHub refuse les demandes sans User-Agent.
        assert!(fil.join().unwrap().contains("user-agent: calendrier-auto/"));
        r
    };
    let version = |v: &str| essai("200 OK", &format!(r#"{{"tag_name": "{v}", "draft": false}}"#));
    assert_eq!(version("2026.12.10"), Ok(Some("2026.12.10".into())));
    assert_eq!(version("v2027.1.1"), Ok(Some("2027.1.1".into())));
    assert_eq!(version("2026.12.9"), Ok(None));
    assert_eq!(version("2026.11.30"), Ok(None));
    assert!(version("essai").is_err());
    assert!(essai("404 Not Found", "{}").unwrap_err().contains("aucune version"));
}

#[test]
fn exports() {
    let d = dossier_vide("export");
    let mut etat = Etat::charger(Stockage::dans(d.clone()).unwrap()).unwrap();
    etat.changer_annee(2028); // bissextile
    assert_eq!(etat.mois(2).len(), 29);
    for (f, debut) in [(Format::Pdf, &b"%PDF"[..]), (Format::Excel, b"PK"), (Format::Html, b"<!DO")]
    {
        for o in [Orientation::Paysage, Orientation::Portrait] {
            let c = d.join(export::nom_propose(&etat, f));
            export::ecrire(&etat, f, o, &c).unwrap();
            assert!(std::fs::read(&c).unwrap().starts_with(debut));
            assert_eq!(Format::depuis(&c), Some(f));
        }
    }
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn export_agenda() {
    let d = dossier_vide("agenda");
    let mut etat = Etat::charger(Stockage::dans(d.clone()).unwrap()).unwrap();
    let mut e = etat.entreprise().unwrap().clone();
    let code = etat.jours()[0].code.clone().unwrap();
    let long = format!("Été ; nuit, {}", "é".repeat(60));
    e.travails.iter_mut().find(|t| t.code == code).unwrap().libelle = long.clone();
    etat.enregistrer(&e, &Renommages::default()).unwrap();
    let c = d.join("a.ics");
    let lire = || {
        let s = std::fs::read_to_string(&c).unwrap();
        assert!(s.split("\r\n").all(|l| l.len() <= 75 && !l.contains('\n')));
        s.replace("\r\n ", "")
    };
    let uids = |s: &str| -> Vec<String> {
        s.lines().filter(|l| l.starts_with("UID:")).map(str::to_owned).collect()
    };

    etat.changer_annee(2028); // bissextile
    export::ecrire(&etat, Format::Agenda, Orientation::Paysage, &c).unwrap();
    let s = lire();
    let avant = uids(&s);
    assert_eq!(avant.len(), 366);
    assert!(s.contains("DTSTART;VALUE=DATE:20281231\r\nDTEND;VALUE=DATE:20290101\r\n"));
    assert!(s.contains(&format!("SUMMARY:{}\r\n", long.replace(';', "\\;").replace(',', "\\,"))));

    // Un second export garde les identifiants ; deux années n'en partagent aucun.
    export::ecrire_agenda(&mut etat, 2028..=2029, &c).unwrap();
    let apres = uids(&lire());
    assert_eq!(apres[..366], avant[..]);
    assert_eq!(apres.iter().collect::<std::collections::HashSet<_>>().len(), 366 + 365);
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn libelles_de_dates() {
    assert_eq!(date_longue(date(2026, 5, 1)), "Vendredi 1er mai 2026");
    assert_eq!((jours_dans_mois(2028, 2), jours_dans_mois(2026, 12)), (29, 31));
}
