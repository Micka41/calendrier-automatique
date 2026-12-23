//! Agenda iCalendar (RFC 5545) : un événement « journée entière » par jour.

use crate::etat::Etat;
use chrono::{Days, Utc};
use std::fmt::Write;

/// Événements de l'année affichée.
pub fn evenements(etat: &Etat) -> String {
    let creation = Utc::now().format("%Y%m%dT%H%M%SZ");
    let origine = empreinte(&[&etat.reglages.entreprise, &etat.reglages.equipe]);
    let mut s = String::new();
    for j in etat.jours() {
        let Some(t) = etat.travail(j.code.as_deref()) else { continue };
        let titre = if t.libelle.is_empty() { &t.code } else { &t.libelle };
        let jour = j.date.format("%Y%m%d");
        ligne(&mut s, "BEGIN:VEVENT");
        // Le même jour garde le même identifiant d'un export à l'autre : l'agenda
        // peut ainsi mettre l'événement à jour au lieu d'en créer un second.
        ligne(&mut s, &format!("UID:{jour}-{origine:016x}@calendrier-auto"));
        ligne(&mut s, &format!("DTSTAMP:{creation}"));
        ligne(&mut s, &format!("DTSTART;VALUE=DATE:{jour}"));
        // Fin non comprise.
        ligne(&mut s, &format!("DTEND;VALUE=DATE:{}", (j.date + Days::new(1)).format("%Y%m%d")));
        ligne(&mut s, &format!("SUMMARY:{}", echapper(titre)));
        // Ne pas marquer la personne comme occupée toute la journée.
        ligne(&mut s, "TRANSP:TRANSPARENT");
        ligne(&mut s, "END:VEVENT");
    }
    s
}

/// Agenda complet autour des événements d'une ou plusieurs années.
pub fn agenda(titre: &str, evenements: &str) -> String {
    let mut s = String::new();
    ligne(&mut s, "BEGIN:VCALENDAR");
    ligne(&mut s, "VERSION:2.0");
    ligne(&mut s, "PRODID:-//Mickaël Picaud//Calendrier Automatique//FR");
    ligne(&mut s, "METHOD:PUBLISH");
    ligne(&mut s, &format!("X-WR-CALNAME:{}", echapper(titre)));
    s.push_str(evenements);
    ligne(&mut s, "END:VCALENDAR");
    s
}

/// Ajoute une ligne, coupée à 75 octets comme l'exige la norme.
fn ligne(s: &mut String, texte: &str) {
    let mut octets = 0;
    for c in texte.chars() {
        if octets + c.len_utf8() > 75 {
            s.push_str("\r\n ");
            octets = 1;
        }
        let _ = s.write_char(c);
        octets += c.len_utf8();
    }
    s.push_str("\r\n");
}

fn echapper(texte: &str) -> String {
    let mut s = String::new();
    for c in texte.chars() {
        match c {
            '\\' | ';' | ',' => s.extend(['\\', c]),
            '\n' => s.push_str("\\n"),
            c if c.is_control() => {}
            c => s.push(c),
        }
    }
    s
}

/// FNV-1a : contrairement au hachage de Rust, identique d'une version à l'autre.
fn empreinte(textes: &[&str]) -> u64 {
    let octets = textes.iter().flat_map(|t| t.bytes().chain([0]));
    octets.fold(0xcbf2_9ce4_8422_2325, |h, o| (h ^ u64::from(o)).wrapping_mul(0x0100_0000_01b3))
}
