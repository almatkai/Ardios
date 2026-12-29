package com.ardia.android.sync

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class LinkPlaceTest {
    private val server = "0123456789abcdef".repeat(4)
    private val address = JSONObject().put("server", server).put("relays", emptyList<String>()).toString()

    private fun pairing() = SyncPairing("phone-1", "Phone", "content://tree", "Ardia Sync", "Ardia Sync", "abc", driveAccount = null)

    @Test
    fun anAddressNeedsAWholeServerKey() {
        assertEquals(server, LinkPlace.of(address, true)?.server)
        for (bad in listOf("", "{}", "[]", address.replace("0123", "012"), address.replace("abcdef", "ABCDEF"), address.replace("0123", "../1"))) {
            assertNull(bad, LinkPlace.of(bad, true))
        }
        assertNull(LinkPlace.of(address + " ".repeat(LinkPlace.LONGEST_ADDRESS), true))
    }

    @Test
    fun aLinkedPhoneIsRememberedWithoutAFolder() {
        val place = LinkPlace.of(address, true)!!
        val linked = pairing().at(SyncLocation.Link(place))
        val read = SyncPairing.fromJson(JSONObject(linked.toJson().toString()))
        assertEquals(linked, read)
        assertTrue(read!!.usesLink && read.treeUri.isEmpty())
    }

    @Test
    fun aDamagedLinkIsNeverReadAsAFolder() {
        val linked = pairing().at(SyncLocation.Link(LinkPlace.of(address, false)!!))
        assertNull(SyncPairing.fromJson(linked.toJson().put("linkAddress", "{}")))
        assertNull(SyncPairing.fromJson(linked.toJson().put("treeUri", "content://tree")))
        assertNull(SyncPairing.fromJson(linked.toJson().put("driveAccount", "a@b.co")))
    }

    @Test
    fun leavingALinkForAFolderDropsTheServer() {
        val linked = pairing().at(SyncLocation.Link(LinkPlace.of(address, false)!!))
        val folder = linked.at(SyncLocation.Folder(SyncFolderPlace("content://other", null, "Other")))
        assertNull(folder.link)
        assertEquals("content://other", folder.treeUri)
    }
}
