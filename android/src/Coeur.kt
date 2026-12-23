package fr.mpicaud.calendrier

import org.json.JSONArray
import org.json.JSONObject
import java.time.LocalDate

class Jour(
    val date: LocalDate,
    val code: String?,
    val perso: Boolean,
    val ferie: String?,
    val vacances: String?,
)

class Poste(val code: String, val libelle: String, val couleur: Int, val nombre: Int)

class Annee(
    val annee: Int,
    val jours: List<Jour>,
    val postes: List<Poste>,
    /** Zone et année des vacances à télécharger. */
    val aCharger: Pair<String, Int>?,
) {
    private val parCode = postes.associateBy { it.code }

    fun poste(jour: Jour): Poste? = parCode[jour.code]

    fun jour(date: LocalDate): Jour = jours[date.dayOfYear - 1]

    fun mois(mois: Int): List<Jour> = jours.filter { it.date.monthValue == mois }
}

/** Un nom et ce qu'il contient : entreprise et équipes, ou pays et zones. */
class Groupe(val nom: String, val contenu: List<String>)

class Choix(
    val version: String,
    val entreprises: List<Groupe>,
    val entreprise: String,
    val equipe: String,
    val paysConnus: List<Groupe>,
    val pays: String,
    val zone: String,
    val vacances: Boolean,
    val maj: Boolean,
)

class ErreurCoeur(message: String) : Exception(message)

/** Calculs et fichiers, en Rust : voir android/coeur/src/lib.rs. */
object Coeur {
    init {
        System.loadLibrary("calendrier")
    }

    @JvmStatic
    private external fun appeler(demande: String): String

    private fun demander(action: String, vararg champs: Pair<String, Any?>): Any? {
        val demande = JSONObject().put("action", action)
        // Une valeur nulle retire le champ : le cœur ne change alors rien.
        for ((nom, valeur) in champs) demande.put(nom, valeur)
        val reponse = JSONObject(appeler(demande.toString()))
        if (reponse.has("erreur")) throw ErreurCoeur(reponse.getString("erreur"))
        return reponse.opt("ok")
    }

    fun ouvrir(dossier: String) {
        demander("ouvrir", "dossier" to dossier)
    }

    fun choix(): Choix {
        val r = demander("choix") as JSONObject
        return Choix(
            version = r.getString("version"),
            entreprises = groupes(r.getJSONArray("entreprises"), "equipes"),
            entreprise = r.getString("entreprise"),
            equipe = r.getString("equipe"),
            paysConnus = groupes(r.getJSONArray("pays_connus"), "zones"),
            pays = r.getString("pays"),
            zone = r.getString("zone"),
            vacances = r.getBoolean("vacances"),
            maj = r.getBoolean("maj"),
        )
    }

    private fun groupes(liste: JSONArray, contenu: String): List<Groupe> =
        liste.objets().map { g ->
            val noms = g.getJSONArray(contenu)
            Groupe(g.getString("nom"), List(noms.length()) { noms.getString(it) })
        }

    fun choisir(
        entreprise: String? = null,
        equipe: String? = null,
        pays: String? = null,
        zone: String? = null,
        vacances: Boolean? = null,
        maj: Boolean? = null,
    ) {
        demander(
            "choisir",
            "entreprise" to entreprise,
            "equipe" to equipe,
            "pays" to pays,
            "zone" to zone,
            "vacances" to vacances,
            "maj" to maj,
        )
    }

    fun annee(annee: Int): Annee {
        val r = demander("annee", "annee" to annee) as JSONObject
        val effective = r.getInt("annee")
        val premier = LocalDate.of(effective, 1, 1)
        val jours = r.getJSONArray("jours").objets().mapIndexed { i, j ->
            Jour(
                date = premier.plusDays(i.toLong()),
                code = j.texte("code"),
                perso = j.getBoolean("perso"),
                ferie = j.texte("ferie"),
                vacances = j.texte("vacances"),
            )
        }
        val postes = r.getJSONArray("postes").objets().map { p ->
            Poste(
                code = p.getString("code"),
                libelle = p.getString("libelle").ifEmpty { p.getString("code") },
                couleur = p.getInt("couleur") or (0xFF shl 24),
                nombre = p.getInt("nombre"),
            )
        }
        val aCharger = r.optJSONObject("a_charger")
            ?.let { it.getString("zone") to it.getInt("annee") }
        return Annee(effective, jours, postes, aCharger)
    }

    /** [code] nul : rétablir le cycle. */
    fun affecter(jours: Collection<LocalDate>, code: String?) {
        demander("affecter", "jours" to JSONArray(jours.map { it.toString() }), "code" to code)
    }

    fun planning(debut: LocalDate, fin: LocalDate): Map<LocalDate, String> {
        val r = demander("planning", "debut" to debut.toString(), "fin" to fin.toString())
        return (r as JSONArray).objets()
            .associate { LocalDate.parse(it.getString("date")) to it.getString("titre") }
    }

    /** Nom de l'entreprise à remplacer si elle existe déjà et que [remplacer] est faux. */
    fun importer(fichier: String, remplacer: Boolean): String? {
        val r = demander("importer", "fichier" to fichier, "remplacer" to remplacer)
        return (r as JSONObject).texte("existe")
    }

    fun supprimerEntreprise() {
        demander("supprimer")
    }

    /** Bloquant : à appeler hors du fil de l'interface. */
    fun telechargerVacances(zone: String, annee: Int, lire: (String) -> String) {
        val pages = JSONArray()
        var lues = 0
        do {
            val adresse = demander(
                "adresse_vacances", "zone" to zone, "annee" to annee, "decalage" to lues,
            )
            val corps = lire(adresse as String)
            val page = demander("page_vacances", "corps" to corps) as JSONObject
            pages.put(corps)
            lues += page.getInt("lignes")
        } while (page.getInt("lignes") > 0 && lues < page.getInt("total"))
        demander("vacances_recues", "zone" to zone, "annee" to annee, "pages" to pages)
    }

    /** Version plus récente publiée, ou null. Bloquant. */
    fun chercherMaj(lire: (String) -> String): String? {
        val corps = lire(demander("adresse_maj") as String)
        return demander("comparer_maj", "corps" to corps) as? String
    }
}

private fun JSONArray.objets(): List<JSONObject> = List(length()) { getJSONObject(it) }

private fun JSONObject.texte(nom: String): String? = if (isNull(nom)) null else getString(nom)
