package fr.mpicaud.calendrier

import android.Manifest
import android.app.Activity
import android.app.AlertDialog
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Bundle
import android.text.SpannableStringBuilder
import android.text.Spanned
import android.text.style.BackgroundColorSpan
import android.text.style.ForegroundColorSpan
import android.view.Gravity
import android.view.Menu
import android.view.MenuItem
import android.widget.Button
import android.widget.LinearLayout
import android.widget.LinearLayout.LayoutParams
import android.widget.LinearLayout.LayoutParams.MATCH_PARENT
import android.widget.LinearLayout.LayoutParams.WRAP_CONTENT
import android.widget.TextView
import android.widget.Toast
import java.io.File
import java.time.LocalDate
import java.util.concurrent.Executors

private const val PAGE_MAJ = "https://github.com/Micka41/calendrier_automatique/releases/latest"
private const val IMPORTER = 1
private const val PERMISSION_AGENDA = 2

/** Années acceptées par le cœur. */
private val ANNEES = 1900..2200

class MainActivity : Activity() {
    private lateinit var vue: VueCalendrier
    private lateinit var titre: TextView
    private lateinit var choix: Choix

    private var annee = LocalDate.now().year
    private var mois = LocalDate.now().monthValue
    private var parAnnee = false

    /** Une seule tâche de fond à la fois : les écritures dans l'agenda se suivent. */
    private val fond = Executors.newSingleThreadExecutor()

    /** Vacances déjà demandées : ne pas insister sans réseau. */
    private val demandees = mutableSetOf<Pair<String, Int>>()

    private val preferences by lazy { getSharedPreferences("android", Context.MODE_PRIVATE) }

    // --------------------------------------------------------- Démarrage

    override fun onCreate(etat: Bundle?) {
        super.onCreate(etat)
        parAnnee = preferences.getBoolean("par_annee", false)
        etat?.let {
            annee = it.getInt("annee")
            mois = it.getInt("mois")
        }
        construire()
        if (!essayer { Coeur.ouvrir(File(filesDir, "donnees").path) }) return
        if (!relire()) return
        invalidateOptionsMenu()
        remplirAgenda()
        if (choix.maj && etat == null) chercherMaj(demande = false)
    }

    override fun onSaveInstanceState(etat: Bundle) {
        super.onSaveInstanceState(etat)
        etat.putInt("annee", annee)
        etat.putInt("mois", mois)
    }

    override fun onResume() {
        super.onResume()
        // La date a pu changer depuis le dernier affichage.
        vue.invalidate()
    }

    override fun onDestroy() {
        fond.shutdown()
        super.onDestroy()
    }

    private fun construire() {
        vue = VueCalendrier(this)
        vue.surJours = ::choisirPoste
        vue.surMois = { mois = it; changerVue(false) }
        vue.surBalayage = ::avancer

        titre = TextView(this).apply {
            gravity = Gravity.CENTER
            textSize = 20f
            setOnClickListener { changerVue(!parAnnee) }
        }
        fun fleche(texte: String, description: String, sens: Int) =
            Button(this, null, android.R.attr.borderlessButtonStyle).apply {
                text = texte
                textSize = 24f
                contentDescription = description
                setOnClickListener { avancer(sens) }
            }
        val barre = LinearLayout(this).apply {
            gravity = Gravity.CENTER_VERTICAL
            addView(fleche("‹", "Précédent", -1), LayoutParams(WRAP_CONTENT, WRAP_CONTENT))
            addView(titre, LayoutParams(0, MATCH_PARENT, 1f))
            addView(fleche("›", "Suivant", 1), LayoutParams(WRAP_CONTENT, WRAP_CONTENT))
        }
        setContentView(
            LinearLayout(this).apply {
                orientation = LinearLayout.VERTICAL
                addView(barre, LayoutParams(MATCH_PARENT, WRAP_CONTENT))
                addView(vue, LayoutParams(MATCH_PARENT, 0, 1f))
            },
        )
    }

    // --------------------------------------------------------- Affichage

    /** Relit les choix, puis affiche. */
    private fun relire(): Boolean = essayer { choix = Coeur.choix() } && afficher()

    private fun afficher(): Boolean = essayer {
        val a = Coeur.annee(annee)
        actionBar?.title = choix.entreprise.ifEmpty { "Calendrier Auto" }
        actionBar?.subtitle = choix.equipe
        titre.text = if (parAnnee) "$annee" else "${MOIS[mois - 1]} $annee"
        vue.montrer(a, mois, parAnnee)
        a.aCharger?.let(::telechargerVacances)
    }

    private fun changerVue(parAnnee: Boolean) {
        this.parAnnee = parAnnee
        preferences.edit().putBoolean("par_annee", parAnnee).apply()
        invalidateOptionsMenu()
        afficher()
    }

    private fun avancer(sens: Int) {
        val cible =
            LocalDate.of(annee, mois, 1).plusMonths(if (parAnnee) 12L * sens else sens.toLong())
        if (cible.year !in ANNEES) return
        annee = cible.year
        mois = cible.monthValue
        afficher()
    }

    // -------------------------------------------------------------- Menu

    override fun onCreateOptionsMenu(menu: Menu): Boolean {
        if (!::choix.isInitialized) return false
        fun ajouter(texte: String, action: () -> Unit): MenuItem =
            menu.add(texte).setOnMenuItemClickListener { action(); true }
        ajouter("Aujourd'hui") {
            annee = LocalDate.now().year
            mois = LocalDate.now().monthValue
            afficher()
        }.setShowAsAction(MenuItem.SHOW_AS_ACTION_ALWAYS)
        ajouter(if (parAnnee) "Vue mois" else "Vue année") { changerVue(!parAnnee) }
        ajouter("Entreprise et équipe…", ::choisirEntreprise)
        ajouter("Pays et vacances…", ::choisirPays)
        ajouter("Remplir un agenda…", ::choisirAgenda)
        ajouter("Importer un calendrier (.cal)…", ::demanderFichier)
        ajouter("Supprimer cette entreprise…", ::supprimer)
        ajouter("Rechercher une mise à jour") { chercherMaj(demande = true) }
        ajouter("Vérifier au démarrage") {
            essayer { Coeur.choisir(maj = !choix.maj) }
            relire()
            invalidateOptionsMenu()
        }.setCheckable(true).setChecked(choix.maj)
        ajouter("À propos", ::aPropos)
        return true
    }

    /** Liste à choix unique ; le toucher vaut validation. */
    private fun liste(titre: String, lignes: List<CharSequence>, actuel: Int, choisir: (Int) -> Unit) =
        AlertDialog.Builder(this)
            .setTitle(titre)
            .setSingleChoiceItems(lignes.toTypedArray(), actuel) { d, i ->
                d.dismiss()
                choisir(i)
            }
            .setNegativeButton("Annuler", null)

    private fun choisirEntreprise() {
        val e = choix.entreprises
        liste("Entreprise", e.map { it.nom }, e.indexOfFirst { it.nom == choix.entreprise }) { i ->
            val equipes = e[i].contenu
            val actuelle = if (e[i].nom == choix.entreprise) equipes.indexOf(choix.equipe) else -1
            liste("Équipe de ${e[i].nom}", equipes, actuelle) { q ->
                modifier { Coeur.choisir(entreprise = e[i].nom, equipe = equipes[q]) }
            }.show()
        }.show()
    }

    private fun choisirPays() {
        val p = choix.paysConnus
        liste("Pays des jours fériés", p.map { it.nom }, p.indexOfFirst { it.nom == choix.pays }) { i ->
            val zones = p[i].contenu
            if (zones.isEmpty()) {
                modifier { Coeur.choisir(pays = p[i].nom) }
                return@liste
            }
            val actuelle = if (choix.vacances) zones.indexOf(choix.zone) + 1 else 0
            liste("Vacances scolaires", listOf("Ne pas les afficher") + zones, actuelle) { z ->
                modifier {
                    Coeur.choisir(
                        pays = p[i].nom,
                        vacances = z > 0,
                        zone = zones.getOrNull(z - 1),
                    )
                }
            }.show()
        }.show()
    }

    private fun supprimer() {
        if (choix.entreprises.isEmpty()) return
        AlertDialog.Builder(this)
            .setTitle("Supprimer ${choix.entreprise} ?")
            .setMessage("Ses équipes et ses jours modifiés seront perdus sur ce téléphone.")
            .setPositiveButton("Supprimer") { _, _ -> modifier { Coeur.supprimerEntreprise() } }
            .setNegativeButton("Annuler", null)
            .show()
    }

    private fun aPropos() {
        AlertDialog.Builder(this)
            .setTitle("Calendrier Automatique ${choix.version}")
            .setMessage(
                "© 2026 Mickaël Picaud\n\n" +
                    "Logiciel libre sous licence GNU GPL version 3, fourni sans aucune garantie.\n" +
                    "https://www.gnu.org/licenses/gpl-3.0.html\n\n" +
                    "Vacances scolaires : ministère de l'Éducation nationale, Licence Ouverte 2.0.",
            )
            .setPositiveButton("OK", null)
            .show()
    }

    // ------------------------------------------------------------- Jours

    private fun choisirPoste(dates: List<LocalDate>) {
        var lue: Annee? = null
        essayer { lue = Coeur.annee(annee) }
        val a = lue ?: return
        val jours = dates.map { a.jour(it) }
        if (a.postes.isEmpty() || jours.isEmpty()) return
        val titre = if (jours.size == 1) {
            (listOf(dateLongue(dates[0])) + listOfNotNull(jours[0].ferie, jours[0].vacances))
                .joinToString(" · ")
        } else {
            "${jours.size} jours, du ${dates.first().dayOfMonth} au ${dateCourte(dates.last())}"
        }
        val lignes = a.postes.map { p ->
            SpannableStringBuilder().apply {
                append("  ${p.code}  ")
                setSpan(BackgroundColorSpan(p.couleur), 0, length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
                setSpan(ForegroundColorSpan(encreSur(p.couleur)), 0, length,
                    Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
                append("   ${p.libelle}")
            }
        }
        val commun = jours.map { it.code }.distinct().singleOrNull()
        val boite = liste(titre, lignes, a.postes.indexOfFirst { it.code == commun }) { i ->
            modifier { Coeur.affecter(dates, a.postes[i].code) }
        }
        if (jours.any { it.perso }) {
            boite.setNeutralButton("Rétablir le cycle") { _, _ ->
                modifier { Coeur.affecter(dates, null) }
            }
        }
        boite.setOnDismissListener { vue.effacerChoix() }.show()
    }

    /** Fait une modification, puis met à jour l'écran et l'agenda. */
    private fun modifier(action: () -> Unit) {
        if (essayer(action) && relire()) remplirAgenda()
    }

    // ------------------------------------------------------------ Agenda

    private fun agendaAutorise() =
        listOf(Manifest.permission.READ_CALENDAR, Manifest.permission.WRITE_CALENDAR)
            .all { checkSelfPermission(it) == PackageManager.PERMISSION_GRANTED }

    private fun choisirAgenda() {
        if (!agendaAutorise()) {
            requestPermissions(
                arrayOf(Manifest.permission.READ_CALENDAR, Manifest.permission.WRITE_CALENDAR),
                PERMISSION_AGENDA,
            )
            return
        }
        var agendas = emptyList<Agenda>()
        if (!essayer { agendas = Agenda.lister(contentResolver) }) return
        if (agendas.isEmpty()) {
            message("Aucun agenda modifiable sur ce téléphone.")
            return
        }
        val cle = preferences.getString("agenda", null)
        val actuel = agendas.firstOrNull { it.cle == cle }
        val lignes = listOf("Aucun") + agendas.map { "${it.nom}\n${it.compte}" }
        liste("Agenda à remplir (de préférence réservé au planning)", lignes,
            agendas.indexOf(actuel) + 1) { i ->
            changerAgenda(actuel, agendas.getOrNull(i - 1))
        }.show()
    }

    private fun changerAgenda(ancien: Agenda?, nouveau: Agenda?) {
        if (nouveau == ancien) return
        fun appliquer() {
            preferences.edit().putString("agenda", nouveau?.cle).apply()
            if (ancien != null) {
                enFond({ Agenda.remplir(contentResolver, ancien.id, emptyMap(), LocalDate.now()) })
            }
            remplirAgenda(annoncer = true)
        }
        if (nouveau == null) return appliquer()
        AlertDialog.Builder(this)
            .setTitle("Remplir « ${nouveau.nom} » ?")
            .setMessage(
                "Un événement par jour y sera écrit, d'aujourd'hui à la fin de l'année " +
                    "prochaine, puis tenu à jour. Vos autres événements ne sont pas touchés.",
            )
            .setPositiveButton("Remplir") { _, _ -> appliquer() }
            .setNegativeButton("Annuler", null)
            .show()
    }

    private fun remplirAgenda(annoncer: Boolean = false) {
        val cle = preferences.getString("agenda", null) ?: return
        if (!agendaAutorise()) return
        enFond({
            // Absent si l'agenda ou son compte a été retiré du téléphone.
            Agenda.lister(contentResolver).firstOrNull { it.cle == cle }?.let {
                val debut = LocalDate.now()
                val planning = Coeur.planning(debut, LocalDate.of(debut.year + 1, 12, 31))
                Agenda.remplir(contentResolver, it.id, planning, debut)
            }
        }) { n -> if (annoncer && n != null) bref("Agenda rempli : $n jours") }
    }

    override fun onRequestPermissionsResult(code: Int, noms: Array<out String>, res: IntArray) {
        super.onRequestPermissionsResult(code, noms, res)
        if (code != PERMISSION_AGENDA) return
        if (agendaAutorise()) choisirAgenda()
        else message("Sans accès à l'agenda, le planning ne peut pas y être écrit. Vous pouvez " +
            "l'autoriser dans les réglages d'Android, à la page de l'application.")
    }

    // ------------------------------------------------------------ Import

    private fun demanderFichier() {
        val demande = Intent(Intent.ACTION_OPEN_DOCUMENT)
            .addCategory(Intent.CATEGORY_OPENABLE)
            .setType("*/*")
        ouvrir { startActivityForResult(demande, IMPORTER) }
    }

    override fun onActivityResult(code: Int, resultat: Int, donnees: Intent?) {
        super.onActivityResult(code, resultat, donnees)
        val source = donnees?.data
        if (code != IMPORTER || resultat != RESULT_OK || source == null) return
        val copie = File(cacheDir, "import.cal")
        val copiee = essayer {
            contentResolver.openInputStream(source)!!.use { entree ->
                copie.outputStream().use { entree.copyTo(it) }
            }
        }
        if (copiee) importer(copie, remplacer = false)
    }

    private fun importer(fichier: File, remplacer: Boolean) {
        var existe: String? = null
        if (!essayer { existe = Coeur.importer(fichier.path, remplacer) }) return
        val nom = existe
        if (nom == null) {
            modifier {}
            return
        }
        AlertDialog.Builder(this)
            .setTitle("$nom existe déjà")
            .setMessage("La remplacer ? Vos jours modifiés sont gardés.")
            .setPositiveButton("Remplacer") { _, _ -> importer(fichier, remplacer = true) }
            .setNegativeButton("Annuler", null)
            .show()
    }

    // ------------------------------------------------------------ Réseau

    private fun telechargerVacances(demande: Pair<String, Int>) {
        // Sans réseau, les dates livrées avec l'application restent affichées.
        if (!demandees.add(demande)) return
        enFond({ Coeur.telechargerVacances(demande.first, demande.second, ::lireAdresse) },
            echec = {}) { afficher() }
    }

    private fun chercherMaj(demande: Boolean) {
        enFond({ Coeur.chercherMaj(::lireAdresse) },
            echec = { if (demande) message("Recherche de mise à jour impossible.\n\n${it.message}") },
        ) { version ->
            if (version != null) annoncerMaj(version)
            else if (demande) bref("Vous avez la dernière version (${choix.version})")
        }
    }

    private fun annoncerMaj(version: String) {
        AlertDialog.Builder(this)
            .setTitle("Version $version disponible")
            .setMessage("Vous avez la ${choix.version}.")
            .setPositiveButton("Télécharger") { _, _ ->
                ouvrir { startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(PAGE_MAJ))) }
            }
            .setNegativeButton("Plus tard", null)
            .show()
    }

    // ------------------------------------------------------------ Outils

    /** Vrai si [action] réussit ; sinon, montre l'erreur. */
    private fun essayer(action: () -> Unit): Boolean = try {
        action()
        true
    } catch (e: Exception) {
        message(e.message ?: e.toString())
        false
    }

    private fun ouvrir(action: () -> Unit) {
        try {
            action()
        } catch (_: ActivityNotFoundException) {
            message("Aucune application ne permet cette action.")
        }
    }

    private fun <T> enFond(
        action: () -> T,
        echec: (Exception) -> Unit = { message(it.message ?: it.toString()) },
        suite: (T) -> Unit = {},
    ) {
        fond.execute {
            val resultat = runCatching(action)
            runOnUiThread {
                if (isFinishing || isDestroyed) return@runOnUiThread
                resultat.onSuccess(suite)
                resultat.onFailure { if (it is Exception) echec(it) else throw it }
            }
        }
    }

    private fun message(texte: String) {
        AlertDialog.Builder(this).setMessage(texte).setPositiveButton("OK", null).show()
    }

    private fun bref(texte: String) = Toast.makeText(this, texte, Toast.LENGTH_LONG).show()
}

private val SEMAINE = listOf("Lundi", "Mardi", "Mercredi", "Jeudi", "Vendredi", "Samedi", "Dimanche")

private fun dateCourte(d: LocalDate): String {
    val jour = if (d.dayOfMonth == 1) "1er" else "${d.dayOfMonth}"
    return "$jour ${MOIS[d.monthValue - 1].lowercase()} ${d.year}"
}

fun dateLongue(d: LocalDate): String = "${SEMAINE[d.dayOfWeek.value - 1]} ${dateCourte(d)}"
