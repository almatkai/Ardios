package com.ardia.android.sync

import com.ardia.mobile.FolderEntry
import com.ardia.mobile.SyncLink
import com.ardia.mobile.SyncLinkException
import com.ardia.mobile.SyncLinkListener

internal class LinkSyncFolder(private val link: SyncLink) : SyncTransport {
    override val accessLost: Boolean get() = link.isRemoved()

    override fun hasAccess(): Boolean = !link.isRemoved()

    override fun resume() = link.resume()

    override fun cancelAll() = link.cancel()

    override fun list(path: String): List<FolderEntry> = link.list(path)

    override fun read(path: String, maxBytes: ULong): ByteArray = link.read(path, maxBytes)

    override fun write(path: String, bytes: ByteArray) = link.write(path, bytes)

    override fun createDirectory(path: String) = link.createDirectory(path)

    override fun remove(path: String) = link.remove(path)

    override fun startDownload(path: String) = Unit

    suspend fun freshAddress(): String? = try {
        link.refreshAddress()
    } catch (error: SyncLinkException) {
        null
    }

    suspend fun follow(changed: () -> Unit) {
        try {
            link.watch(object : SyncLinkListener {
                override fun changed() = changed()
            })
        } catch (error: SyncLinkException) {
        }
    }

    suspend fun leave() = link.hangUp()
}

data class LinkPlace(val address: String, val server: String, val isComputer: Boolean) {
    val keyName: String get() = keyNameOf(server)

    companion object {
        private const val SERVER_CHARS = 64
        const val LONGEST_ADDRESS = 4096

        fun keyNameOf(server: String): String = "link-${server.take(48)}"

        fun of(address: String, isComputer: Boolean): LinkPlace? {
            if (address.length > LONGEST_ADDRESS) return null
            val server = runCatching { org.json.JSONObject(address).getString("server") }.getOrNull() ?: return null
            if (server.length != SERVER_CHARS || !server.all { it in '0'..'9' || it in 'a'..'f' }) return null
            return LinkPlace(address, server, isComputer)
        }
    }
}

internal fun linkProblem(error: SyncLinkException): String = when (error) {
    is SyncLinkException.BadCode -> "Ardios can’t read this code. Make a new one and scan it."
    is SyncLinkException.Expired -> "This code was already used or has expired. Make a new one and scan it."
    is SyncLinkException.Declined -> "The request wasn’t approved. Make a new code to try again."
    is SyncLinkException.Removed -> "This phone was removed. Scan a new code to connect it again."
    is SyncLinkException.Full -> "Too many devices are connected. Remove one first."
    is SyncLinkException.Unreachable -> "Ardios can’t reach it. Make sure it’s on and connected to the internet."
}
