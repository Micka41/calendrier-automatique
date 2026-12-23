//! Page HTML autonome, imprimable.

use super::{GRIS_VACANCES, Orientation, ROUGE, mention, rvb};
use crate::calxml::echapper;
use crate::dates::{MOIS, date_cellule};
use crate::etat::Etat;
use crate::modele::texte_clair_sur;
use std::fmt::Write;

fn style_poste(couleur: u32) -> String {
    let encre = if texte_clair_sur(couleur) { "#fff" } else { "#000" };
    format!("background:#{:06X};color:{encre}", rvb(couleur))
}

pub fn construire(etat: &Etat, orientation: Orientation) -> String {
    let titre = echapper(&etat.titre());
    let annee = etat.annee();
    let format = match orientation {
        Orientation::Paysage => "landscape",
        Orientation::Portrait => "portrait",
    };
    let mut s = format!(
        r#"<!DOCTYPE html>
<html lang="fr">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Calendrier {annee} - {titre}</title>
<style>
@page {{ size: A4 {format}; margin: 8mm }}
body {{ font: 12px Arial, "Liberation Sans", sans-serif; margin: 16px; color: #000; background: #fff;
  -webkit-print-color-adjust: exact; print-color-adjust: exact }}
h1 {{ font-size: 28px; margin: 0; display: inline }}
h2 {{ font-size: 16px; margin: 0 0 0 12px; display: inline }}
.legende {{ margin: 8px 0 12px }}
.legende span {{ display: inline-block; margin-right: 16px }}
.legende b {{ display: inline-block; min-width: 22px; text-align: center; border: 1px solid #000; margin-right: 4px }}
.defile {{ overflow-x: auto }}
table {{ border-collapse: collapse; width: 100%; margin-bottom: 12px; text-align: center }}
th {{ border: 2px solid #000; padding: 2px }}
td {{ border: 1px solid #999; padding: 1px 2px; white-space: nowrap }}
td.p {{ border-right: 2px solid #000 }}
tr > td:first-child {{ border-left: 2px solid #000 }}
tr:last-child > td {{ border-bottom: 2px solid #000 }}
.v {{ background: #{GRIS_VACANCES:06X} }}
.d {{ color: #{ROUGE:06X} }}
.f {{ color: #{ROUGE:06X}; font-weight: bold }}
.m {{ font-weight: bold; text-decoration: underline }}
footer {{ color: #555; font-size: 11px }}
@media print {{ body {{ margin: 0; font-size: 7.5pt }} .defile {{ overflow: visible }} }}
</style>
</head>
<body>
<h1>{annee}</h1><h2>{titre}</h2>
<div class="legende">
"#
    );
    for (t, n) in etat.bilan().into_iter().filter(|(_, n)| *n > 0) {
        let _ = writeln!(
            s,
            "<span><b style=\"{}\">{}</b>{} ({n} j)</span>",
            style_poste(t.couleur),
            echapper(&t.code),
            echapper(&t.libelle)
        );
    }
    s.push_str("</div>\n<div class=\"defile\">\n");
    for mois in orientation.rangees() {
        s.push_str("<table>\n<tr>");
        for m in mois.clone() {
            let _ = write!(s, "<th colspan=\"2\">{}</th>", MOIS[m as usize - 1]);
        }
        s.push_str("</tr>\n");
        for l in 0..31 {
            s.push_str("<tr>");
            for m in mois.clone() {
                let Some(j) = etat.mois(m).get(l) else {
                    s.push_str("<td></td><td class=\"p\"></td>");
                    continue;
                };
                let mut classes = Vec::new();
                if j.vacances.is_some() {
                    classes.push("v");
                }
                if j.ferie.is_some() {
                    classes.push("f");
                } else if j.dimanche() {
                    classes.push("d");
                }
                let bulle: Vec<&str> =
                    [&j.ferie, &j.vacances].into_iter().filter_map(|x| x.as_deref()).collect();
                let _ = write!(
                    s,
                    "<td class=\"{}\" title=\"{}\">{}</td>",
                    classes.join(" "),
                    echapper(&bulle.join(", ")),
                    date_cellule(j.date)
                );
                match etat.travail(j.code.as_deref()) {
                    Some(t) => {
                        let _ = write!(
                            s,
                            "<td class=\"p{}\" style=\"{}\" title=\"{}\">{}</td>",
                            if j.perso() { " m" } else { "" },
                            style_poste(t.couleur),
                            echapper(&t.libelle),
                            echapper(&t.code)
                        );
                    }
                    None => s.push_str("<td class=\"p\"></td>"),
                }
            }
            s.push_str("</tr>\n");
        }
        s.push_str("</table>\n");
    }
    let _ = write!(s, "</div>\n<footer>{}</footer>\n</body>\n</html>\n", echapper(&mention(etat)));
    s
}
