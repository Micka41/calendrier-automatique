//! PDF A4 d'une page, texte en Helvetica (police intégrée aux lecteurs PDF).

use super::{GRIS_VACANCES, Orientation, ROUGE, mention, rvb};
use crate::dates::{MOIS, date_cellule};
use crate::etat::Etat;
use crate::modele::texte_clair_sur;
use pdf_writer::{Content, Finish, Name, Pdf, Rect, Ref, Str, TextStr};

/// Chasses AFM d'Helvetica, caractères 32 à 126, en millièmes de cadratin.
#[rustfmt::skip]
const NORMAL: [u16; 95] = [
    278,278,355,556,556,889,667,191,333,333,389,584,278,333,278,278,556,556,556,556,556,556,556,556,
    556,556,278,278,584,584,584,556,1015,667,667,722,722,667,611,778,722,278,500,667,556,833,722,778,
    667,778,722,667,611,722,667,944,667,667,611,278,278,278,469,556,333,556,556,500,556,556,278,556,
    556,222,222,500,222,833,556,556,556,556,333,500,278,556,500,722,500,500,500,334,260,334,584,
];
#[rustfmt::skip]
const GRAS: [u16; 95] = [
    278,333,474,556,556,889,722,238,333,333,389,584,278,333,278,278,556,556,556,556,556,556,556,556,
    556,556,333,333,584,584,584,611,975,722,722,722,722,667,611,778,722,278,556,722,611,833,722,778,
    667,778,722,667,611,722,667,944,667,667,611,333,278,333,584,556,333,556,611,556,611,556,333,611,
    611,278,278,556,278,889,611,611,611,611,389,556,333,611,556,778,556,556,500,389,280,389,584,
];

/// Encodage WinAnsi (Windows-1252).
fn winansi(s: &str) -> Vec<u8> {
    s.chars()
        .map(|c| match c {
            ' '..='~' | '\u{a0}'..='\u{ff}' => c as u32 as u8,
            '€' => 0x80,
            'Œ' => 0x8C,
            '’' => 0x92,
            '–' => 0x96,
            '—' => 0x97,
            'œ' => 0x9C,
            'Ÿ' => 0x9F,
            _ => b'?',
        })
        .collect()
}

fn largeur(s: &str, gras: bool, taille: f32) -> f32 {
    let table = if gras { &GRAS } else { &NORMAL };
    let total: u32 = s
        .chars()
        .map(|c| {
            // Une lettre accentuée a la chasse de la lettre de base.
            let base = match c {
                'à'..='å' => 'a',
                'À'..='Å' => 'A',
                'ç' => 'c',
                'Ç' => 'C',
                'è'..='ë' => 'e',
                'È'..='Ë' => 'E',
                'ì'..='ï' => 'i',
                'Ì'..='Ï' => 'I',
                'ñ' => 'n',
                'ò'..='ö' => 'o',
                'Ò'..='Ö' => 'O',
                'ù'..='ü' => 'u',
                'Ù'..='Ü' => 'U',
                c => c,
            };
            let i = (base as u32).wrapping_sub(32) as usize;
            u32::from(table.get(i).copied().unwrap_or(600))
        })
        .sum();
    total as f32 * taille / 1000.0
}

struct Page {
    contenu: Content,
    hauteur: f32,
}

/// Rectangle en points, origine en haut à gauche.
#[derive(Clone, Copy)]
struct Zone {
    x: f32,
    y: f32,
    l: f32,
    h: f32,
}

impl Page {
    fn couleur(&mut self, rvb: u32) {
        let [_, r, v, b] = rvb.to_be_bytes().map(|o| f32::from(o) / 255.0);
        self.contenu.set_fill_rgb(r, v, b);
    }

    fn fond(&mut self, z: Zone, rvb: u32) {
        self.couleur(rvb);
        self.contenu.rect(z.x, self.hauteur - z.y - z.h, z.l, z.h).fill_nonzero();
    }

    fn cadre(&mut self, z: Zone, epaisseur: f32) {
        self.contenu.set_line_width(epaisseur);
        self.contenu.rect(z.x, self.hauteur - z.y - z.h, z.l, z.h).stroke();
    }

    /// Texte à partir de `x`, ligne de base à `y` depuis le haut.
    fn texte(&mut self, x: f32, y: f32, s: &str, gras: bool, taille: f32, rvb: u32) {
        self.couleur(rvb);
        let police = if gras { Name(b"FB") } else { Name(b"FN") };
        self.contenu.begin_text().set_font(police, taille).next_line(x, self.hauteur - y);
        self.contenu.show(Str(&winansi(s))).end_text();
    }

    /// Texte centré, réduit si besoin pour tenir dans la zone.
    fn centre(&mut self, z: Zone, s: &str, gras: bool, taille: f32, rvb: u32) {
        let place = z.l - 2.0;
        let brut = largeur(s, gras, taille);
        let taille = if brut > place { taille * place / brut } else { taille };
        let x = z.x + (z.l - largeur(s, gras, taille)) / 2.0;
        self.texte(x, z.y + z.h / 2.0 + taille * 0.35, s, gras, taille, rvb);
    }
}

pub fn construire(etat: &Etat, orientation: Orientation) -> Vec<u8> {
    let (lp, hp) = match orientation {
        Orientation::Paysage => (842.0_f32, 595.0_f32),
        Orientation::Portrait => (595.0, 842.0),
    };
    const MARGE: f32 = 24.0;
    const TITRE: f32 = 44.0;
    const PIED: f32 = 14.0;
    const ENTRE_RANGEES: f32 = 10.0;

    let mut p = Page { contenu: Content::new(), hauteur: hp };

    // En-tête : année, entreprise et équipe, légende.
    let annee = etat.annee().to_string();
    p.texte(MARGE, MARGE + 20.0, &annee, true, 26.0, 0);
    let x = MARGE + largeur(&annee, true, 26.0) + 14.0;
    p.texte(x, MARGE + 11.0, &etat.titre(), true, 12.0, 0);
    let mut x = x;
    for (t, n) in etat.bilan().into_iter().filter(|(_, n)| *n > 0) {
        let carre = Zone { x, y: MARGE + 17.0, l: 14.0, h: 10.0 };
        p.fond(carre, rvb(t.couleur));
        p.cadre(carre, 0.4);
        let encre = if texte_clair_sur(t.couleur) { 0xFFFFFF } else { 0 };
        p.centre(carre, &t.code, false, 7.5, encre);
        let libelle = format!("{} ({n} j)", t.libelle);
        p.texte(x + 17.0, MARGE + 25.0, &libelle, false, 8.0, 0);
        x += 17.0 + largeur(&libelle, false, 8.0) + 10.0;
    }

    let rangees = orientation.rangees();
    let place = hp - 2.0 * MARGE - TITRE - PIED - ENTRE_RANGEES * (rangees.len() - 1) as f32;
    let h = place / rangees.len() as f32 / 32.0;
    let l = (lp - 2.0 * MARGE) / rangees[0].clone().count() as f32;
    let taille = (h * 0.62).min(8.5);

    for (r, mois) in rangees.iter().enumerate() {
        let haut = MARGE + TITRE + r as f32 * (32.0 * h + ENTRE_RANGEES);
        for (c, m) in mois.clone().enumerate() {
            let x = MARGE + c as f32 * l;
            let entete = Zone { x, y: haut, l, h };
            p.centre(entete, MOIS[m as usize - 1], true, taille, 0);
            for (i, j) in etat.mois(m).iter().enumerate() {
                let y = haut + (i + 1) as f32 * h;
                let date = Zone { x, y, l: l * 0.55, h };
                let poste = Zone { x: x + date.l, y, l: l - date.l, h };
                if j.vacances.is_some() {
                    p.fond(date, GRIS_VACANCES);
                }
                let rouge = j.dimanche() || j.ferie.is_some();
                let encre = if rouge { ROUGE } else { 0 };
                p.centre(date, &date_cellule(j.date), j.ferie.is_some(), taille, encre);
                if let Some(t) = etat.travail(j.code.as_deref()) {
                    p.fond(poste, rvb(t.couleur));
                    let encre = if texte_clair_sur(t.couleur) { 0xFFFFFF } else { 0 };
                    p.centre(poste, &t.code, j.perso(), taille, encre);
                }
                p.cadre(date, 0.3);
                p.cadre(poste, 0.3);
            }
            p.cadre(entete, 1.0);
            p.cadre(Zone { x, y: haut, l, h: 32.0 * h }, 1.0);
        }
    }
    p.texte(MARGE, hp - MARGE, &mention(etat), false, 7.0, 0x555555);

    let [catalogue, pages, page, contenu, normal, gras, info] = [1, 2, 3, 4, 5, 6, 7].map(Ref::new);
    let mut pdf = Pdf::new();
    pdf.catalog(catalogue).pages(pages);
    pdf.pages(pages).kids([page]).count(1);
    let mut pg = pdf.page(page);
    pg.media_box(Rect::new(0.0, 0.0, lp, hp)).parent(pages).contents(contenu);
    pg.resources().fonts().pair(Name(b"FN"), normal).pair(Name(b"FB"), gras);
    pg.finish();
    for (id, nom) in [(normal, &b"Helvetica"[..]), (gras, b"Helvetica-Bold")] {
        pdf.type1_font(id).base_font(Name(nom)).encoding_predefined(Name(b"WinAnsiEncoding"));
    }
    pdf.stream(contenu, &p.contenu.finish());
    pdf.document_info(info)
        .title(TextStr(&format!("Calendrier {annee} - {}", etat.titre())))
        .creator(TextStr("Calendrier Automatique"));
    pdf.finish()
}
