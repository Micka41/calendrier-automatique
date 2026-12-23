package fr.mpicaud.calendrier

import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.RectF
import android.graphics.Typeface
import java.time.DayOfWeek
import java.time.LocalDate
import kotlin.math.max
import kotlin.math.min

val MOIS = listOf(
    "Janvier", "Février", "Mars", "Avril", "Mai", "Juin",
    "Juillet", "Août", "Septembre", "Octobre", "Novembre", "Décembre",
)
private val JOURS = listOf("lun", "mar", "mer", "jeu", "ven", "sam", "dim")

/** Couleurs du thème, et taille d'un dp en pixels. */
class Style(val texte: Int, val accent: Int, val sombre: Boolean, val dp: Float) {
    val vacances = if (sombre) 0xFF5A5A5A.toInt() else 0xFFD3D3D3.toInt()
    val rouge = if (sombre) 0xFFFF8A80.toInt() else 0xFFD00000.toInt()
    val trait = if (sombre) 0xFF606060.toInt() else 0xFFB0B0B0.toInt()

    /** Repères tracés sur les postes : l'accent du thème sombre y serait trop pâle. */
    val repere = if (encreSur(accent) == Color.WHITE) accent else 0xFF0B57D0.toInt()
}

fun encreSur(couleur: Int): Int {
    val luminosite =
        0.299 * Color.red(couleur) + 0.587 * Color.green(couleur) + 0.114 * Color.blue(couleur)
    return if (luminosite < 140) Color.WHITE else Color.BLACK
}

/** Dessin du calendrier, sans rien savoir des gestes ni de l'écran. */
class Dessin(private val style: Style) {
    private val dp = style.dp
    private val fond = Paint(Paint.ANTI_ALIAS_FLAG)
    private val bord = Paint(Paint.ANTI_ALIAS_FLAG).apply { this.style = Paint.Style.STROKE }
    private val encre = Paint(Paint.ANTI_ALIAS_FLAG).apply { textAlign = Paint.Align.CENTER }
    private val normal = Typeface.DEFAULT
    private val gras = Typeface.DEFAULT_BOLD

    // ------------------------------------------------------------ Outils

    private fun remplir(c: Canvas, r: RectF, couleur: Int, rayon: Float = 0f) {
        fond.color = couleur
        c.drawRoundRect(r, rayon, rayon, fond)
    }

    private fun entourer(c: Canvas, r: RectF, couleur: Int, largeur: Float) {
        bord.color = couleur
        bord.strokeWidth = largeur
        c.drawRect(r.left + largeur / 2, r.top + largeur / 2, r.right - largeur / 2,
            r.bottom - largeur / 2, bord)
    }

    /** Texte centré en hauteur sur [y], réduit pour tenir dans [largeur]. */
    private fun ecrire(
        c: Canvas,
        texte: String,
        x: Float,
        y: Float,
        taille: Float,
        largeur: Float,
        couleur: Int,
        police: Typeface = normal,
        cote: Paint.Align = Paint.Align.CENTER,
    ) {
        encre.typeface = police
        encre.textAlign = cote
        encre.color = couleur
        encre.textSize = taille
        val l = encre.measureText(texte)
        if (l > largeur) encre.textSize = taille * largeur / l
        c.drawText(texte, x, y - (encre.ascent() + encre.descent()) / 2, encre)
    }

    private fun largeurDe(texte: String, taille: Float): Float {
        encre.typeface = normal
        encre.textSize = taille
        return encre.measureText(texte)
    }

    // -------------------------------------------------------------- Mois

    /** Cases d'un mois : la semaine commence le lundi. */
    private class Grille(val zone: RectF, premier: LocalDate) {
        val decalage = premier.dayOfWeek.value - 1
        val nombre = premier.lengthOfMonth()
        val semaines = (decalage + nombre + 6) / 7
        val l = zone.width() / 7
        val h = zone.height() / semaines

        fun case(jour: Int): RectF {
            val i = decalage + jour - 1
            val x = zone.left + i % 7 * l
            val y = zone.top + i / 7 * h
            return RectF(x, y, x + l, y + h)
        }

        fun jourA(x: Float, y: Float): Int? {
            if (!zone.contains(x, y)) return null
            val colonne = ((x - zone.left) / l).toInt().coerceIn(0, 6)
            val ligne = ((y - zone.top) / h).toInt().coerceIn(0, semaines - 1)
            return (ligne * 7 + colonne - decalage + 1).takeIf { it in 1..nombre }
        }
    }

    private fun grilleDuMois(zone: RectF, premier: LocalDate) =
        Grille(RectF(zone.left, zone.top + 24 * dp, zone.right, zone.bottom), premier)

    fun jourA(zone: RectF, annee: Int, mois: Int, x: Float, y: Float): LocalDate? {
        val premier = LocalDate.of(annee, mois, 1)
        return grilleDuMois(zone, premier).jourA(x, y)?.let { premier.withDayOfMonth(it) }
    }

    fun mois(
        c: Canvas,
        zone: RectF,
        annee: Annee,
        mois: Int,
        aujourdhui: LocalDate,
        choisis: Set<LocalDate>,
    ) {
        val g = grilleDuMois(zone, LocalDate.of(annee.annee, mois, 1))
        JOURS.forEachIndexed { i, nom ->
            val couleur = if (i == 6) style.rouge else style.texte
            ecrire(c, nom, zone.left + (i + 0.5f) * g.l, zone.top + 12 * dp, 13 * dp, g.l,
                couleur, gras)
        }
        for (j in annee.mois(mois)) jour(c, g.case(j.date.dayOfMonth), annee, j, aujourdhui)
        for (d in choisis) {
            if (d.year == annee.annee && d.monthValue == mois) {
                entourer(c, g.case(d.dayOfMonth), style.repere, 3 * dp)
            }
        }
    }

    private fun jour(c: Canvas, case: RectF, annee: Annee, j: Jour, aujourdhui: LocalDate) {
        val r = RectF(case.left + dp, case.top + dp, case.right - dp, case.bottom - dp)
        val bandeau = min(22 * dp, r.height() * 0.4f)
        val milieu = r.top + bandeau / 2
        val chome = j.ferie != null || j.date.dayOfWeek == DayOfWeek.SUNDAY

        if (j.vacances != null) {
            remplir(c, RectF(r.left, r.top, r.right, r.top + bandeau), style.vacances)
        }
        var couleur = if (chome) style.rouge else style.texte
        val centre = r.left + 13 * dp
        if (j.date == aujourdhui) {
            val rayon = bandeau / 2
            remplir(c, RectF(centre - 12 * dp, r.top, centre + 12 * dp, r.top + bandeau),
                style.accent, rayon)
            couleur = encreSur(style.accent)
        }
        val police = if (j.ferie != null || j.date == aujourdhui) gras else normal
        ecrire(c, j.date.dayOfMonth.toString(), centre, milieu, bandeau * 0.68f, 22 * dp,
            couleur, police)
        // Le nom du férié seulement s'il reste lisible ; sinon, il est dans la fiche du jour.
        val place = r.right - centre - 15 * dp
        if (j.ferie != null && largeurDe(j.ferie, 10 * dp) <= place) {
            ecrire(c, j.ferie, r.right - 2 * dp, milieu, 10 * dp, place, style.rouge, normal,
                Paint.Align.RIGHT)
        }

        val corps = RectF(r.left, r.top + bandeau, r.right, r.bottom)
        val poste = annee.poste(j)
        if (poste != null) {
            remplir(c, corps, poste.couleur)
            val e = encreSur(poste.couleur)
            val x = corps.centerX()
            val libelle = poste.libelle != poste.code && corps.height() > 34 * dp
            val y = if (libelle) corps.top + corps.height() * 0.38f else corps.centerY()
            val taille = min(corps.height() * 0.45f, 24 * dp)
            ecrire(c, poste.code, x, y, taille, corps.width() - 4 * dp, e, gras)
            if (libelle) {
                ecrire(c, poste.libelle, x, corps.top + corps.height() * 0.78f, 11 * dp,
                    corps.width() - 4 * dp, e)
            }
            if (j.perso) {
                fond.color = style.repere
                c.drawCircle(corps.right - 6 * dp, corps.top + 6 * dp, 3.5f * dp, fond)
            }
        }
        entourer(c, r, style.trait, max(1f, dp / 2))
    }

    // ------------------------------------------------------------- Année

    private class Mosaique(val zone: RectF, dp: Float) {
        /** Assez de colonnes pour que les mois restent à peu près carrés. */
        val colonnes = if (zone.width() < zone.height()) 3
            else if (zone.width() < zone.height() * 2) 4 else 6
        val lignes = 12 / colonnes
        val marge = 5 * dp

        fun case(mois: Int): RectF {
            val l = zone.width() / colonnes
            val h = zone.height() / lignes
            val x = zone.left + (mois - 1) % colonnes * l
            val y = zone.top + (mois - 1) / colonnes * h
            return RectF(x + marge, y + marge, x + l - marge, y + h - marge)
        }
    }

    fun moisA(zone: RectF, x: Float, y: Float): Int? =
        (1..12).firstOrNull { Mosaique(zone, dp).case(it).contains(x, y) }

    fun annee(c: Canvas, zone: RectF, annee: Annee, aujourdhui: LocalDate) {
        val mosaique = Mosaique(zone, dp)
        for (m in 1..12) {
            val r = mosaique.case(m)
            val titre = min(20 * dp, r.height() * 0.16f)
            val courant = aujourdhui.year == annee.annee && aujourdhui.monthValue == m
            ecrire(c, MOIS[m - 1], r.centerX(), r.top + titre / 2, titre * 0.72f, r.width(),
                if (courant) style.accent else style.texte, gras)
            // Six semaines partout, pour des cases de même taille d'un mois à l'autre.
            val premier = LocalDate.of(annee.annee, m, 1)
            val semaines = (premier.dayOfWeek.value - 1 + premier.lengthOfMonth() + 6) / 7
            val lettres = titre * 0.7f
            JOURS.forEachIndexed { i, nom ->
                ecrire(c, nom.take(1).uppercase(), r.left + (i + 0.5f) * r.width() / 7,
                    r.top + titre + lettres / 2, lettres * 0.8f, r.width() / 7,
                    if (i == 6) style.rouge else style.texte)
            }
            val haut = r.top + titre + lettres
            val bas = haut + (r.bottom - haut) * semaines / 6
            val g = Grille(RectF(r.left, haut, r.right, bas), premier)
            for (j in annee.mois(m)) petitJour(c, g.case(j.date.dayOfMonth), annee, j, aujourdhui)
        }
    }

    private fun petitJour(c: Canvas, case: RectF, annee: Annee, j: Jour, aujourdhui: LocalDate) {
        val r = RectF(case.left + dp / 4, case.top + dp / 4, case.right - dp / 4,
            case.bottom - dp / 4)
        val poste = annee.poste(j)
        poste?.let { remplir(c, r, it.couleur) }
        val chome = j.ferie != null || j.date.dayOfWeek == DayOfWeek.SUNDAY
        val couleur = when {
            poste == null -> if (chome) style.rouge else style.texte
            // Sur un poste clair, le rouge reste lisible quel que soit le thème.
            chome && encreSur(poste.couleur) == Color.BLACK -> 0xFFD00000.toInt()
            else -> encreSur(poste.couleur)
        }
        ecrire(c, j.date.dayOfMonth.toString(), r.centerX(), r.centerY(),
            min(r.height() * 0.62f, r.width() * 0.62f), r.width(), couleur,
            if (chome) gras else normal)
        if (j.vacances != null) {
            remplir(c, RectF(r.left, r.bottom - 2 * dp, r.right, r.bottom), 0xFF808080.toInt())
        }
        if (j.date == aujourdhui) entourer(c, r, style.repere, 2.5f * dp)
    }

    // ----------------------------------------------------------- Légende

    /** Postes et nombre de jours ; renvoie la hauteur utilisée. [c] nul : mesurer. */
    fun legende(c: Canvas?, x0: Float, y0: Float, largeur: Float, postes: List<Poste>): Float {
        val ligne = 26 * dp
        val taille = 13 * dp
        var x = x0
        var y = y0
        for (p in postes) {
            val texte = "${p.libelle} : ${p.nombre} j"
            val l = 32 * dp + largeurDe(texte, taille) + 14 * dp
            if (x > x0 && x + l > x0 + largeur) {
                x = x0
                y += ligne
            }
            if (c != null) {
                val pastille = RectF(x, y + 3 * dp, x + 26 * dp, y + ligne - 3 * dp)
                remplir(c, pastille, p.couleur, 4 * dp)
                bord.color = style.trait
                bord.strokeWidth = max(1f, dp / 2)
                c.drawRoundRect(pastille, 4 * dp, 4 * dp, bord)
                ecrire(c, p.code, pastille.centerX(), pastille.centerY(), taille, 24 * dp,
                    encreSur(p.couleur), gras)
                ecrire(c, texte, x + 32 * dp, pastille.centerY(), taille, largeur - 32 * dp,
                    style.texte, normal, Paint.Align.LEFT)
            }
            x += l
        }
        return if (postes.isEmpty()) 0f else y + ligne - y0
    }
}
