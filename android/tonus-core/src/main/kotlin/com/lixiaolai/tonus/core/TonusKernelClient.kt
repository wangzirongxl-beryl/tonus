package com.lixiaolai.tonus.core

import com.spina.tonus.generated.SpinaKernelBridge
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.jsonObject

internal object TonusKernelNative {
    @JvmStatic
    external fun openHandle(cfg: ByteArray, outSnap: Array<ByteArray?>): Long
}

/**
 * Thread-safe typed Kotlin control-plane client over the fixed 7-symbol `cabi-bytes v1` boundary.
 * Serializes all handle lifetime operations (`open`, `dispatch`, `snapshot`, `pollEffects`, `close`)
 * under `lock` so concurrent callers can never use-after-free or double-free a native handle.
 * Gracefully reports `isOpen == false` in JVM unit tests without native `.so`.
 */
class TonusKernelClient : AutoCloseable {
    private val json = Json { ignoreUnknownKeys = true }
    private val lock = Any()
    private var handle: Long = 0L

    val isOpen: Boolean
        get() = synchronized(lock) { handle != 0L }

    fun open(cfgJson: String = "{}"): JsonObject? = synchronized(lock) {
        if (handle != 0L) return@synchronized snapshotLocked()
        if (!TonusNative.isAvailable) return@synchronized null
        var opened = 0L
        return@synchronized runCatching {
            val abi = SpinaKernelBridge.spinaKernelAbiVersion()
            if (abi != SpinaKernelBridge.EXPECTED_ABI_VERSION) return@runCatching null
            val outSnap = arrayOfNulls<ByteArray>(1)
            opened = TonusKernelNative.openHandle(cfgJson.toByteArray(Charsets.UTF_8), outSnap)
            if (opened == 0L) return@runCatching null
            val rawSnap = outSnap[0] ?: run {
                runCatching { SpinaKernelBridge.spinaKernelClose(opened) }
                opened = 0L
                return@runCatching null
            }
            val parsed = json.parseToJsonElement(rawSnap.toString(Charsets.UTF_8)).jsonObject
            handle = opened
            opened = 0L
            parsed
        }.getOrElse {
            if (opened != 0L) runCatching { SpinaKernelBridge.spinaKernelClose(opened) }
            null
        }
    }

    fun dispatch(cmdJson: String): JsonObject? = synchronized(lock) {
        val h = handle
        if (h == 0L || !TonusNative.isAvailable) return@synchronized null
        runCatching {
            val raw = SpinaKernelBridge.spinaKernelDispatch(h, cmdJson.toByteArray(Charsets.UTF_8))
            json.parseToJsonElement(raw.toString(Charsets.UTF_8)).jsonObject
        }.getOrNull()
    }

    fun snapshot(): JsonObject? = synchronized(lock) { snapshotLocked() }

    private fun snapshotLocked(): JsonObject? {
        val h = handle
        if (h == 0L || !TonusNative.isAvailable) return null
        return runCatching {
            val raw = SpinaKernelBridge.spinaKernelSnapshot(h)
            json.parseToJsonElement(raw.toString(Charsets.UTF_8)).jsonObject
        }.getOrNull()
    }

    fun pollEffects(maxItems: Int = 16): JsonObject? = synchronized(lock) {
        val h = handle
        if (h == 0L || !TonusNative.isAvailable) return@synchronized null
        runCatching {
            val raw = SpinaKernelBridge.spinaKernelPollEffects(h, maxItems)
            json.parseToJsonElement(raw.toString(Charsets.UTF_8)).jsonObject
        }.getOrNull()
    }

    fun ok(response: JsonObject?): Boolean =
        (response?.get("ok") as? JsonPrimitive)?.booleanOrNull == true

    override fun close() = synchronized(lock) {
        val h = handle
        handle = 0L
        if (h != 0L && TonusNative.isAvailable) {
            runCatching { SpinaKernelBridge.spinaKernelClose(h) }
        }
    }
}
