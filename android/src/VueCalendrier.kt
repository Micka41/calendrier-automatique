package fr.mpicaud.calendrier

import android.content.Context
import android.content.res.Configuration
import android.graphics.Canvas
import android.graphics.RectF
import android.view.GestureDetector
import android.view.HapticFeedbackConstants
import android.view.MotionEvent
import android.view.View
import java.time.LocalDate
import kotlin.math.abs

/**
 * Le calendrier à l'écran. Toucher un jour le choisit ; un appui long puis un
 * glissement en choisit plusieurs ; balayer change de mois ou d'année.
 */
class VueCalendrier(context: Context) : View(context) {
    /** Jours choisis, toujours dans le mois affiché. */
    var surJours: (List<LocalDate>) -> Unit = {}
    var surMois: (Int) -> Unit = {}
    var surBalayage: (Int) -> Unit = {}

    private var annee: Annee? = null
    private var mois = 1
    private var parAnnee = false
    private var legende: List<Poste> = emptyList()

    /** Premier et dernier jours de la sélection en cours. */
    private var choix: Pair<LocalDate, LocalDate>? = null
    private var etendre = false

    private val dp = resources.displayMetrics.density
    private val dessin = Dessin(
        Style(
            texte = couleurDuTheme(android.R.attr.textColorPrimary),
            accent = couleurDuTheme(android.R.attr.colorAccent),
            sombre = resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK ==
                Configuration.UI_MODE_NIGHT_YES,
            dp = dp,
        ),
    )

    private fun couleurDuTheme(attribut: Int): Int {
        val t = context.obtainStyledAttributes(intArrayOf(attribut))
        try {
            return t.getColor(0, 0xFF808080.toInt())
        } finally {
            t.recycle()
        }
    }

    fun montrer(annee: Annee, mois: Int, parAnnee: Boolean) {
        this.annee = annee
        this.mois = mois
        this.parAnnee = parAnnee
        legende = if (parAnnee) annee.postes else {
            val jours = annee.mois(mois).groupingBy { it.code }.eachCount()
            annee.postes.map { Poste(it.code, it.libelle, it.couleur, jours[it.code] ?: 0) }
        }.filter { it.nombre > 0 }
        contentDescription = (if (parAnnee) "Année" else MOIS[mois - 1]) + " ${annee.annee}. " +
            legende.joinToString { "${it.libelle} : ${it.nombre} jours" }
        choix = null
        invalidate()
    }

    fun effacerChoix() {
        choix = null
        invalidate()
    }

    private fun hauteurLegende() = dessin.legende(null, 0f, 0f, width - 16 * dp, legende)

    private fun zone() =
        RectF(8 * dp, 0f, width - 8 * dp, height - hauteurLegende() - 12 * dp)

    private fun joursChoisis(): List<LocalDate> {
        val (a, b) = choix ?: return emptyList()
        val debut = minOf(a, b)
        return List((maxOf(a, b).toEpochDay() - debut.toEpochDay()).toInt() + 1) {
            debut.plusDays(it.toLong())
        }
    }

    override fun onDraw(canvas: Canvas) {
        val a = annee ?: return
        val zone = zone()
        val aujourdhui = LocalDate.now()
        if (parAnnee) dessin.annee(canvas, zone, a, aujourdhui)
        else dessin.mois(canvas, zone, a, mois, aujourdhui, joursChoisis().toSet())
        dessin.legende(canvas, 8 * dp, zone.bottom + 6 * dp, width - 16 * dp, legende)
    }

    private fun jourA(e: MotionEvent): LocalDate? =
        annee?.let { dessin.jourA(zone(), it.annee, mois, e.x, e.y) }

    private val gestes = GestureDetector(
        context,
        object : GestureDetector.SimpleOnGestureListener() {
            override fun onDown(e: MotionEvent) = true

            override fun onSingleTapUp(e: MotionEvent): Boolean {
                if (parAnnee) {
                    dessin.moisA(zone(), e.x, e.y)?.let(surMois)
                } else {
                    jourA(e)?.let {
                        choix = it to it
                        invalidate()
                        surJours(joursChoisis())
                    }
                }
                return true
            }

            override fun onLongPress(e: MotionEvent) {
                if (parAnnee) return
                val jour = jourA(e) ?: return
                performHapticFeedback(HapticFeedbackConstants.LONG_PRESS)
                choix = jour to jour
                etendre = true
                invalidate()
            }

            override fun onFling(
                debut: MotionEvent?,
                fin: MotionEvent,
                vitesseX: Float,
                vitesseY: Float,
            ): Boolean {
                val dx = fin.x - (debut?.x ?: return false)
                if (abs(vitesseX) < abs(vitesseY) || abs(dx) < 48 * dp) return false
                surBalayage(if (dx < 0) 1 else -1)
                return true
            }
        },
    )

    override fun onTouchEvent(e: MotionEvent): Boolean {
        if (etendre) {
            when (e.actionMasked) {
                MotionEvent.ACTION_MOVE -> jourA(e)?.let { jour ->
                    choix = choix?.copy(second = jour)
                    invalidate()
                }
                MotionEvent.ACTION_UP -> {
                    etendre = false
                    surJours(joursChoisis())
                }
                MotionEvent.ACTION_CANCEL -> {
                    etendre = false
                    effacerChoix()
                }
            }
        }
        return gestes.onTouchEvent(e) || super.onTouchEvent(e)
    }
}
