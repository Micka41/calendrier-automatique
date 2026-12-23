//! Les demandes de l'application Android, dans l'ordre où elle les fait.

use calendrier::repondre;
use serde_json::{Value, json};

fn ok(demande: Value) -> Value {
    let r: Value = serde_json::from_str(&repondre(&demande.to_string())).unwrap();
    assert!(r.get("erreur").is_none(), "{demande} : {r}");
    r["ok"].clone()
}

fn erreur(demande: &str) -> String {
    let r: Value = serde_json::from_str(&repondre(demande)).unwrap();
    r["erreur"].as_str().unwrap().to_owned()
}

// Un seul test : l'état est global, comme dans l'application.
#[test]
fn parcours() {
    let d = std::env::temp_dir().join(format!("calendrier-coeur-{}", std::process::id()));
    assert_eq!(erreur(r#"{"action":"choix"}"#), "données non ouvertes");
    assert!(erreur("n'importe quoi").contains("expected"));
    ok(json!({ "action": "ouvrir", "dossier": d }));

    // Un champ absent ne change rien.
    ok(json!({ "action": "choisir", "entreprise": "Pyrex", "equipe": "Equipe F" }));
    ok(json!({ "action": "choisir", "vacances": false }));
    let c = ok(json!({ "action": "choix" }));
    assert_eq!((&c["equipe"], &c["vacances"]), (&json!("Equipe F"), &json!(false)));

    let annee = || ok(json!({ "action": "annee", "annee": 2026 }));
    let a = annee();
    assert_eq!(a["jours"].as_array().unwrap().len(), 365);
    let nombres: i64 =
        a["postes"].as_array().unwrap().iter().map(|p| p["nombre"].as_i64().unwrap()).sum();
    assert_eq!(nombres, 365);

    // Jour modifié, visible dans le planning de l'agenda, puis rétabli.
    let ancien = a["jours"][358]["code"].clone();
    let postes = a["postes"].as_array().unwrap();
    let autre = postes.iter().find(|p| p["code"] != ancien).unwrap();
    ok(json!({ "action": "affecter", "jours": ["2026-12-25"], "code": autre["code"] }));
    assert_eq!(annee()["jours"][358]["perso"], true);
    let p = ok(json!({ "action": "planning", "debut": "2026-12-25", "fin": "2027-01-31" }));
    assert_eq!(p.as_array().unwrap().len(), 7 + 31);
    assert_eq!(p[0], json!({ "date": "2026-12-25", "titre": autre["libelle"] }));
    ok(json!({ "action": "affecter", "jours": ["2026-12-25"] }));
    assert_eq!(annee()["jours"][358], a["jours"][358]);

    // Import : demande avant de remplacer.
    let copie = d.join("copie.cal");
    std::fs::copy(d.join("Entreprises/Pyrex.cal"), &copie).unwrap();
    let importer = |r: bool| ok(json!({ "action": "importer", "fichier": copie, "remplacer": r }));
    assert_eq!(importer(false), json!({ "existe": "Pyrex" }));
    assert_eq!(importer(true), json!({ "importe": "Pyrex" }));
    ok(json!({ "action": "supprimer" }));
    assert_eq!(importer(false), json!({ "importe": "Pyrex" }));

    // Vacances téléchargées par Kotlin.
    ok(json!({ "action": "choisir", "vacances": true, "zone": "Zone B" }));
    assert_eq!(annee()["a_charger"], json!({ "zone": "Zone B", "annee": 2026 }));
    let page = json!({ "total_count": 1, "results": [{ "description": "Essai",
        "start_date": "2026-06-01T22:00:00+00:00", "end_date": "2026-06-02T22:00:00+00:00" }] })
    .to_string();
    let compte = ok(json!({ "action": "page_vacances", "corps": page }));
    assert_eq!(compte, json!({ "lignes": 1, "total": 1 }));
    ok(json!({ "action": "vacances_recues", "zone": "Zone B", "annee": 2026, "pages": [page] }));
    let a = annee();
    assert_eq!((&a["jours"][152]["vacances"], &a["a_charger"]), (&json!("Essai"), &Value::Null));
    std::fs::remove_dir_all(d).unwrap();
}
