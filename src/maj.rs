//! Recherche d'une version plus récente dans les releases du dépôt GitHub.

/// Page de la dernière version, ouverte dans le navigateur.
pub const PAGE: &str = "https://github.com/Micka41/calendrier-automatique/releases/latest";
pub const API: &str = "https://api.github.com/repos/Micka41/calendrier-automatique/releases/latest";

pub const ACTUELLE: &str = env!("CARGO_PKG_VERSION");

/// Numéro de la version publiée si elle est plus récente que celle-ci.
#[cfg(not(target_os = "android"))]
pub fn chercher() -> Result<Option<String>, String> {
    chercher_depuis(API, ACTUELLE)
}

#[cfg(not(target_os = "android"))]
pub fn chercher_depuis(url: &str, actuelle: &str) -> Result<Option<String>, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(10)))
        .user_agent(concat!("calendrier-auto/", env!("CARGO_PKG_VERSION")))
        .build()
        .into();
    let corps = agent
        .get(url)
        .header("Accept", "application/vnd.github+json")
        .call()
        .and_then(|mut r| r.body_mut().read_to_string())
        .map_err(|e| match e {
            ureq::Error::StatusCode(404) => "aucune version publiée sur GitHub".into(),
            e => e.to_string(),
        })?;
    analyser(&corps, actuelle)
}

/// Compare la réponse de GitHub à la version `actuelle`.
pub fn analyser(corps: &str, actuelle: &str) -> Result<Option<String>, String> {
    #[derive(serde::Deserialize)]
    struct Release {
        tag_name: String,
    }
    let r: Release = serde_json::from_str(corps).map_err(|e| e.to_string())?;
    let publiee = r.tag_name.trim_start_matches('v');
    let numero = nombres(publiee).ok_or_else(|| format!("version illisible : {}", r.tag_name))?;
    Ok((Some(numero) > nombres(actuelle)).then(|| publiee.to_owned()))
}

/// « 2026.12.10 » -> [2026, 12, 10], pour comparer des nombres et non des textes.
fn nombres(version: &str) -> Option<Vec<u32>> {
    version.split('.').map(|n| n.parse().ok()).collect()
}
