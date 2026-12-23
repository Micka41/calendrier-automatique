//! Calendrier Automatique : calendrier de travail posté.

pub mod calxml;
pub mod cli;
pub mod dates;
pub mod edition;
pub mod etat;
pub mod export;
pub mod feries;
pub mod maj;
pub mod modele;
pub mod stockage;
#[cfg(not(target_os = "android"))]
pub mod ui;
pub mod vacances;
