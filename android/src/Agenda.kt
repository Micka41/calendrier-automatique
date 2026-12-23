package fr.mpicaud.calendrier

import android.content.ContentProviderOperation
import android.content.ContentResolver
import android.content.ContentUris
import android.provider.CalendarContract
import android.provider.CalendarContract.Calendars
import android.provider.CalendarContract.Events
import java.time.LocalDate

/** Écriture du planning dans un agenda du téléphone, que Google synchronise ensuite. */
class Agenda(val id: Long, val nom: String, val compte: String) {
    /** Pour le retrouver : son numéro change d'un téléphone à l'autre. */
    val cle get() = "$compte\n$nom"

    /** Événement déjà présent. */
    class Existant(val id: Long, val date: LocalDate, val titre: String)

    class Travaux(
        val aSupprimer: List<Long>,
        val aRenommer: Map<Long, String>,
        val aAjouter: Map<LocalDate, String>,
    )

    companion object {
        /** Reconnaît nos événements : les autres ne sont jamais touchés. */
        const val MARQUE = "Ajouté par Calendrier Automatique"

        private const val JOUR_MS = 86_400_000L

        /** Agendas dans lesquels on a le droit d'écrire. */
        fun lister(resolveur: ContentResolver): List<Agenda> {
            val res = mutableListOf<Agenda>()
            resolveur.query(
                Calendars.CONTENT_URI,
                arrayOf(Calendars._ID, Calendars.CALENDAR_DISPLAY_NAME, Calendars.ACCOUNT_NAME),
                "${Calendars.CALENDAR_ACCESS_LEVEL} >= ${Calendars.CAL_ACCESS_CONTRIBUTOR}",
                null,
                Calendars.CALENDAR_DISPLAY_NAME,
            )?.use {
                while (it.moveToNext()) {
                    res += Agenda(it.getLong(0), it.getString(1) ?: "", it.getString(2) ?: "")
                }
            }
            return res
        }

        /** Ce qui manque ou a changé, pour ne pas tout réécrire à chaque fois. */
        fun comparer(existants: List<Existant>, voulus: Map<LocalDate, String>): Travaux {
            val aSupprimer = mutableListOf<Long>()
            val aRenommer = mutableMapOf<Long, String>()
            val restants = voulus.toMutableMap()
            for (e in existants) {
                // Déjà traité (doublon) ou jour sans poste : à supprimer.
                val titre = restants.remove(e.date)
                if (titre == null) aSupprimer += e.id
                else if (titre != e.titre) aRenommer[e.id] = titre
            }
            return Travaux(aSupprimer, aRenommer, restants)
        }

        /**
         * Aligne l'agenda sur [voulus] à partir de [debut] ; les jours passés
         * restent tels quels. Bloquant. Renvoie le nombre d'événements modifiés.
         */
        fun remplir(
            resolveur: ContentResolver,
            id: Long,
            voulus: Map<LocalDate, String>,
            debut: LocalDate,
        ): Int {
            val existants = mutableListOf<Existant>()
            resolveur.query(
                Events.CONTENT_URI,
                arrayOf(Events._ID, Events.DTSTART, Events.TITLE),
                "${Events.CALENDAR_ID} = ? AND ${Events.DESCRIPTION} = ? AND " +
                    "${Events.DTSTART} >= ? AND ${Events.DELETED} = 0",
                arrayOf(id.toString(), MARQUE, debutUtc(debut).toString()),
                null,
            )?.use {
                while (it.moveToNext()) {
                    val date = LocalDate.ofEpochDay(Math.floorDiv(it.getLong(1), JOUR_MS))
                    existants += Existant(it.getLong(0), date, it.getString(2) ?: "")
                }
            }
            val travaux = comparer(existants, voulus)
            val operations = ArrayList<ContentProviderOperation>()
            for (e in travaux.aSupprimer) {
                operations += ContentProviderOperation.newDelete(adresse(e)).build()
            }
            for ((e, titre) in travaux.aRenommer) {
                operations += ContentProviderOperation.newUpdate(adresse(e))
                    .withValue(Events.TITLE, titre).build()
            }
            for ((date, titre) in travaux.aAjouter) {
                operations += ContentProviderOperation.newInsert(Events.CONTENT_URI)
                    .withValue(Events.CALENDAR_ID, id)
                    .withValue(Events.TITLE, titre)
                    .withValue(Events.DESCRIPTION, MARQUE)
                    .withValue(Events.ALL_DAY, 1)
                    // Une journée entière se note de minuit à minuit, en UTC.
                    .withValue(Events.EVENT_TIMEZONE, "UTC")
                    .withValue(Events.DTSTART, debutUtc(date))
                    .withValue(Events.DTEND, debutUtc(date) + JOUR_MS)
                    // Ne pas marquer la personne comme occupée toute la journée.
                    .withValue(Events.AVAILABILITY, Events.AVAILABILITY_FREE)
                    .build()
            }
            // Un envoi trop gros serait refusé par Android.
            for (lot in operations.chunked(100)) {
                resolveur.applyBatch(CalendarContract.AUTHORITY, ArrayList(lot))
            }
            return operations.size
        }

        private fun debutUtc(date: LocalDate): Long = date.toEpochDay() * JOUR_MS

        private fun adresse(evenement: Long) =
            ContentUris.withAppendedId(Events.CONTENT_URI, evenement)
    }
}
