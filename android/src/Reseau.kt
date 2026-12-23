package fr.mpicaud.calendrier

import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL

/** Contenu d'une adresse. Bloquant : à appeler hors du fil de l'interface. */
fun lireAdresse(adresse: String): String {
    val c = URL(adresse).openConnection() as HttpURLConnection
    try {
        c.connectTimeout = 10_000
        c.readTimeout = 20_000
        c.setRequestProperty("User-Agent", "calendrier-auto-android")
        when (val statut = c.responseCode) {
            200 -> return c.inputStream.use { it.readBytes().decodeToString() }
            404 -> throw IOException("rien n'est publié à cette adresse")
            else -> throw IOException("réponse $statut du serveur")
        }
    } finally {
        c.disconnect()
    }
}
