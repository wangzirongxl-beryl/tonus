package com.lixiaolai.tonus.ui.components

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.VolumeUp
import androidx.compose.material.icons.rounded.ArrowDownward
import androidx.compose.material.icons.rounded.ArrowUpward
import androidx.compose.material.icons.rounded.CheckCircle
import androidx.compose.material.icons.rounded.Mic
import androidx.compose.material.icons.rounded.MicOff
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedCard
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableDoubleStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.lixiaolai.tonus.core.TonusDirectionKind
import com.lixiaolai.tonus.core.TonusNative
import com.lixiaolai.tonus.core.TonusSignalKind
import com.lixiaolai.tonus.core.TuningStringDef
import com.lixiaolai.tonus.data.TonusStore
import com.lixiaolai.tonus.data.triggerHaptic
import com.lixiaolai.tonus.ui.theme.LocalTonusExtraColors
import com.lixiaolai.tonus.ui.theme.TonusExtraColors
import com.lixiaolai.tonus.ui.theme.TonusTokens
import java.util.Locale
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.sin

data class TunerGaugeLayout(
    val radiusPx: Float,
    val cxPx: Float,
    val cyPx: Float,
    val zeroLabelTopYPx: Float,
    val zeroLabelBottomYPx: Float,
    val needleStartYPx: Float,
    val needleEndYPx: Float,
    val ballTopYPx: Float,
)

object TunerGaugeMath {
    const val INNER_CENTS_RANGE = 50f
    const val INNER_ARC_FRACTION = 0.70f
    const val OUTER_CENTS_RANGE = 230f
    const val DIRECTION_HYSTERESIS_CENTS = 6f

    fun layoutMetrics(
        widthPx: Float,
        heightPx: Float,
        zeroLabelHeightPx: Float,
        density: Float,
    ): TunerGaugeLayout {
        val ballRadiusPx = 8f * density
        val labelGapPx = 3f * density
        val bottomPadPx = 6f * density
        val topClearancePx = (zeroLabelHeightPx + labelGapPx + ballRadiusPx + 2f * density).coerceAtLeast(24f * density)
        val availRadiusByH = ((heightPx - topClearancePx - bottomPadPx) / 0.78f).coerceAtLeast(40f * density)
        val radiusPx = minOf(widthPx * 0.43f, availRadiusByH)
        val cxPx = widthPx * 0.5f
        val cyPx = radiusPx + topClearancePx
        val zeroLabelTopYPx = (cyPx - radiusPx - ballRadiusPx - labelGapPx - zeroLabelHeightPx).coerceAtLeast(0f)
        val zeroLabelBottomYPx = zeroLabelTopYPx + zeroLabelHeightPx
        val needleStartYPx = cyPx - radiusPx * 0.22f
        val needleEndYPx = cyPx - (radiusPx - 8f * density)
        val ballTopYPx = cyPx - radiusPx - ballRadiusPx
        return TunerGaugeLayout(
            radiusPx = radiusPx,
            cxPx = cxPx,
            cyPx = cyPx,
            zeroLabelTopYPx = zeroLabelTopYPx,
            zeroLabelBottomYPx = zeroLabelBottomYPx,
            needleStartYPx = needleStartYPx,
            needleEndYPx = needleEndYPx,
            ballTopYPx = ballTopYPx,
        )
    }

    fun needleNorm(cents: Float, hasSignal: Boolean = true): Float {
        if (!hasSignal || !cents.isFinite()) return 0f
        val sign = if (cents < 0f) -1f else 1f
        val absC = abs(cents)
        if (absC <= INNER_CENTS_RANGE) {
            return sign * (absC / INNER_CENTS_RANGE) * INNER_ARC_FRACTION
        }
        val t = ((absC - INNER_CENTS_RANGE) / (OUTER_CENTS_RANGE - INNER_CENTS_RANGE)).coerceIn(0f, 1f)
        val smoothOuter = t * (2f - t)
        return sign * (INNER_ARC_FRACTION + (1f - INNER_ARC_FRACTION) * smoothOuter)
    }

    fun heroDisplayMidi(
        hasPitch: Boolean,
        matchedStringIndex: Int,
        detectedMidi: Int,
        presetStrings: List<TuningStringDef>,
    ): Int? {
        if (!hasPitch) return null
        if (matchedStringIndex in presetStrings.indices) {
            return presetStrings[matchedStringIndex].midi
        }
        return detectedMidi
    }

    fun pitchColor(
        cents: Float,
        toleranceCents: Float,
        inTune: Boolean,
        extra: TonusExtraColors,
    ): Color {
        val absC = if (cents.isFinite()) abs(cents) else 0f
        if (inTune || absC <= toleranceCents) return extra.accentBright
        val d = (absC - toleranceCents.coerceAtLeast(0f)).coerceAtLeast(0f)
        return when {
            d < 14f -> lerp(extra.accentBright, extra.limeIndicator, d / 14f)
            d < 36f -> lerp(extra.limeIndicator, extra.flatIndicator, (d - 14f) / 22f)
            else -> lerp(extra.flatIndicator, extra.coralIndicator, ((d - 36f) / 54f).coerceIn(0f, 1f))
        }
    }
}

class TunerDirectionPillState {
    var isLockHeld: Boolean = false
        private set
    private var heldStringIndex: Int = -1

    fun update(
        hasSignal: Boolean,
        inTune: Boolean,
        cents: Float,
        toleranceCents: Float,
        matchedStringIndex: Int,
        hysteresisCents: Float = TunerGaugeMath.DIRECTION_HYSTERESIS_CENTS,
    ): Boolean {
        if (!hasSignal || !cents.isFinite()) {
            isLockHeld = false
            heldStringIndex = -1
            return false
        }
        if (isLockHeld && matchedStringIndex != heldStringIndex) {
            isLockHeld = false
        }
        if (inTune || abs(cents) <= toleranceCents) {
            isLockHeld = true
            heldStringIndex = matchedStringIndex
            return true
        }
        if (isLockHeld && abs(cents) <= toleranceCents + hysteresisCents) {
            return true
        }
        isLockHeld = false
        heldStringIndex = -1
        return false
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun TunerGaugeCard(
    store: TonusStore,
    onToggleMic: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val extra = LocalTonusExtraColors.current
    val cs = MaterialTheme.colorScheme
    val hasPitch = store.frame.signalState == TonusSignalKind.PITCH && store.frame.frequencyHz > 0f
    val rawCents = if (hasPitch) store.frame.cents else 0f
    val cents = if (hasPitch) rawCents.coerceIn(-TunerGaugeMath.OUTER_CENTS_RANGE, TunerGaugeMath.OUTER_CENTS_RANGE) else 0f
    val tol = store.toleranceCents.toFloat()
    val pillState = remember { TunerDirectionPillState() }
    val inTuneNow = hasPitch && (store.frame.inTune || store.frame.direction == TonusDirectionKind.PERFECT)
    val calmInTune = pillState.update(
        hasSignal = hasPitch,
        inTune = inTuneNow,
        cents = rawCents,
        toleranceCents = tol,
        matchedStringIndex = store.frame.matchedStringIndex,
    )
    val effectiveDir = if (!hasPitch) {
        TonusDirectionKind.NONE
    } else if (calmInTune) {
        TonusDirectionKind.PERFECT
    } else {
        store.frame.direction
    }
    val indicatorColor = if (!hasPitch) {
        cs.onSurfaceVariant
    } else {
        TunerGaugeMath.pitchColor(rawCents, tol, inTuneNow, extra)
    }

    var strobePhase by remember { mutableDoubleStateOf(0.0) }
    LaunchedEffect(hasPitch, cents) {
        if (!hasPitch) {
            strobePhase = 0.0
            return@LaunchedEffect
        }
        var lastNs = 0L
        while (true) {
            withFrameNanos { ns ->
                if (lastNs != 0L) {
                    val dt = (ns - lastNs) / 1_000_000_000.0
                    strobePhase = (strobePhase + dt * cents * 0.18) % 1.0
                }
                lastNs = ns
            }
        }
    }

    val statusText = when {
        hasPitch && effectiveDir == TonusDirectionKind.PERFECT -> store.t("tuner", "inTune", "In Tune")
        hasPitch && effectiveDir == TonusDirectionKind.LOW -> store.t("tuner", "tooLow", "Flat · Tighten")
        hasPitch && effectiveDir == TonusDirectionKind.HIGH -> store.t("tuner", "tooHigh", "Sharp · Loosen")
        store.micActive -> store.t("tuner", "listenReady", "Listening · Pluck a string")
        else -> store.t("tuner", "micOff", "Paused")
    }
    val statusIcon = when {
        hasPitch && effectiveDir == TonusDirectionKind.PERFECT -> Icons.Rounded.CheckCircle
        hasPitch && effectiveDir == TonusDirectionKind.LOW -> Icons.Rounded.ArrowUpward
        hasPitch && effectiveDir == TonusDirectionKind.HIGH -> Icons.Rounded.ArrowDownward
        store.micActive -> Icons.Rounded.Mic
        else -> Icons.Rounded.MicOff
    }

    OutlinedCard(
        modifier = modifier,
        shape = RoundedCornerShape(TonusTokens.radiusLG),
        colors = CardDefaults.outlinedCardColors(containerColor = cs.surfaceContainerLow),
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(TonusTokens.spaceXL),
            verticalArrangement = Arrangement.spacedBy(TonusTokens.spaceMD),
        ) {
            FlowRow(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalArrangement = Arrangement.spacedBy(TonusTokens.spaceXS),
            ) {
                Row(
                    modifier = Modifier.padding(end = TonusTokens.spaceSM),
                    horizontalArrangement = Arrangement.spacedBy(TonusTokens.spaceXS),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Icon(
                        imageVector = statusIcon,
                        contentDescription = null,
                        tint = indicatorColor,
                        modifier = Modifier.size(TonusTokens.spaceLG),
                    )
                    Text(
                        text = statusText,
                        style = MaterialTheme.typography.labelLarge,
                        color = indicatorColor,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                Text(
                    text = "A4 ${store.a4Hz.toInt()} Hz · ±${store.toleranceCents.toInt()}¢",
                    style = MaterialTheme.typography.labelMedium,
                    color = cs.onSurfaceVariant,
                    fontFamily = FontFamily.Monospace,
                    maxLines = 1,
                    softWrap = false,
                )
            }

            // Arc gauge Canvas
            val trackColor = cs.outlineVariant
            val bandColor = extra.accentBright.copy(alpha = 0.45f)
            val tickMinorColor = cs.onSurfaceVariant.copy(alpha = 0.45f)
            val tickMajorColor = cs.onSurfaceVariant.copy(alpha = 0.8f)
            val centerTickColor = extra.accentBright
            val needleColor = if (hasPitch) indicatorColor else cs.onSurfaceVariant.copy(alpha = 0.5f)
            val tickLabelMeasurer = rememberTextMeasurer()
            val tickLabelStyle = TextStyle(
                fontSize = TonusTokens.microLabelFont,
                fontFamily = FontFamily.Monospace,
                color = tickMajorColor,
            )
            Canvas(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(TonusTokens.gaugeHeight)
                    .semantics {
                        contentDescription = if (hasPitch) String.format(Locale.US, "Pitch gauge %.1f cents", cents) else "Pitch gauge no signal"
                    },
            ) {
                val zeroMeasured = tickLabelMeasurer.measure("0", style = tickLabelStyle.copy(color = centerTickColor, fontWeight = FontWeight.Bold))
                val metrics = TunerGaugeMath.layoutMetrics(
                    widthPx = size.width,
                    heightPx = size.height,
                    zeroLabelHeightPx = zeroMeasured.size.height.toFloat(),
                    density = density,
                )
                val radius = metrics.radiusPx
                val cx = metrics.cxPx
                val cy = metrics.cyPx
                val arcSize = Size(radius * 2f, radius * 2f)
                val topLeft = Offset(cx - radius, cy - radius)

                drawArc(
                    color = trackColor,
                    startAngle = -145f,
                    sweepAngle = 110f,
                    useCenter = false,
                    topLeft = topLeft,
                    size = arcSize,
                    style = Stroke(width = 10.dp.toPx(), cap = StrokeCap.Round),
                )
                val tolSpan = TunerGaugeMath.needleNorm(tol, hasSignal = true) * 55f
                drawArc(
                    color = bandColor,
                    startAngle = -90f - tolSpan,
                    sweepAngle = tolSpan * 2f,
                    useCenter = false,
                    topLeft = topLeft,
                    size = arcSize,
                    style = Stroke(width = 10.dp.toPx(), cap = StrokeCap.Round),
                )
                val allTicks = listOf(-200, -100) + (-50..50 step 5).toList() + listOf(100, 200)
                for (tick in allTicks) {
                    val deg = -90f + TunerGaugeMath.needleNorm(tick.toFloat(), hasSignal = true) * 55f
                    val rad = Math.toRadians(deg.toDouble())
                    val isMajor = (tick % 10 == 0 && abs(tick) <= 50) || abs(tick) == 200
                    val inner = radius - (if (isMajor) 16.dp.toPx() else 8.dp.toPx()) - 4.dp.toPx()
                    val outer = radius - 4.dp.toPx()
                    drawLine(
                        color = if (tick == 0) centerTickColor else if (isMajor) tickMajorColor else tickMinorColor,
                        start = Offset(cx + (cos(rad) * inner).toFloat(), cy + (sin(rad) * inner).toFloat()),
                        end = Offset(cx + (cos(rad) * outer).toFloat(), cy + (sin(rad) * outer).toFloat()),
                        strokeWidth = if (tick == 0) 3.dp.toPx() else 1.dp.toPx(),
                        cap = StrokeCap.Round,
                    )
                    if (tick == 0) {
                        // Place '0' above the arc ball so the vertical needle never strikes through it.
                        drawText(
                            zeroMeasured,
                            topLeft = Offset(cx - zeroMeasured.size.width * 0.5f, metrics.zeroLabelTopYPx),
                        )
                    } else if (tick == -50 || tick == -25 || tick == 25 || tick == 50) {
                        val label = if (tick > 0) "+$tick" else "$tick"
                        val lr = tickLabelMeasurer.measure(label, style = tickLabelStyle)
                        val labelR = radius - 30.dp.toPx()
                        val lx = cx + (cos(rad) * labelR).toFloat() - lr.size.width * 0.5f
                        val ly = cy + (sin(rad) * labelR).toFloat() - lr.size.height * 0.5f
                        drawText(lr, topLeft = Offset(lx, ly))
                    }
                }
                val nDeg = -90f + TunerGaugeMath.needleNorm(rawCents, hasSignal = hasPitch) * 55f
                val nRad = Math.toRadians(nDeg.toDouble())
                val nLen = radius - 8.dp.toPx()
                drawLine(
                    color = needleColor,
                    start = Offset(cx, cy - radius * 0.22f),
                    end = Offset(cx + (cos(nRad) * nLen).toFloat(), cy + (sin(nRad) * nLen).toFloat()),
                    strokeWidth = TonusTokens.strokeNeedle.toPx(),
                    cap = StrokeCap.Round,
                )
                drawCircle(
                    color = needleColor,
                    radius = 8.dp.toPx(),
                    center = Offset(cx + (cos(nRad) * radius).toFloat(), cy + (sin(nRad) * radius).toFloat()),
                )
            }

            // Feathered strobe ribbon inside rounded capsule trough
            val troughBg = cs.surfaceContainerHighest.copy(alpha = 0.6f)
            val strobeFg = indicatorColor
            val centerMark = cs.onSurface
            val edgeFadeBg = cs.surfaceContainerLow
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(TonusTokens.strobeHeight)
                    .clip(RoundedCornerShape(TonusTokens.radiusSM))
                    .background(troughBg),
            ) {
                Canvas(modifier = Modifier.matchParentSize()) {
                    val cols = 16
                    val stepW = size.width / cols
                    val shift = strobePhase.toFloat() * stepW
                    val alpha = if (hasPitch) (if (abs(cents) <= tol) 0.8f else 0.45f) else 0.14f
                    for (i in -1..cols + 1) {
                        val x = i * stepW + shift + 2.dp.toPx()
                        drawRoundRect(
                            color = strobeFg.copy(alpha = alpha),
                            topLeft = Offset(x, 0f),
                            size = Size((stepW - 4.dp.toPx()).coerceAtLeast(4.dp.toPx()), size.height),
                            cornerRadius = CornerRadius(5.dp.toPx(), 5.dp.toPx()),
                        )
                    }
                    // Feather left/right edges into card surface
                    drawRect(
                        brush = Brush.horizontalGradient(
                            0f to edgeFadeBg,
                            0.08f to Color.Transparent,
                            0.92f to Color.Transparent,
                            1f to edgeFadeBg,
                        ),
                    )
                    drawLine(
                        color = centerMark,
                        start = Offset(size.width * 0.5f, 0f),
                        end = Offset(size.width * 0.5f, size.height),
                        strokeWidth = TonusTokens.strokeMed.toPx(),
                    )
                }
            }

            // Note / Octave + Cents / Hz readout
            val displayMidi = TunerGaugeMath.heroDisplayMidi(
                hasPitch = hasPitch,
                matchedStringIndex = store.frame.matchedStringIndex,
                detectedMidi = store.frame.detectedMidi,
                presetStrings = store.currentPreset?.strings.orEmpty(),
            )
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.Bottom,
            ) {
                Row(
                    verticalAlignment = Alignment.Bottom,
                    horizontalArrangement = Arrangement.spacedBy(TonusTokens.spaceXS),
                ) {
                    Text(
                        text = if (displayMidi != null) store.spelledNoteName(displayMidi) else "—",
                        fontSize = TonusTokens.noteHeroFont,
                        fontWeight = FontWeight.Bold,
                        color = indicatorColor,
                    )
                    if (displayMidi != null) {
                        Text(
                            text = "${displayMidi / 12 - 1}",
                            fontSize = TonusTokens.noteOctaveFont,
                            fontWeight = FontWeight.SemiBold,
                            color = cs.onSurfaceVariant,
                            modifier = Modifier.padding(bottom = TonusTokens.spaceSM),
                        )
                    }
                }
                Column(horizontalAlignment = Alignment.End) {
                    Text(
                        text = if (hasPitch) String.format(Locale.US, "%+.1f¢", store.frame.cents) else "— ¢",
                        fontSize = TonusTokens.centsFont,
                        fontWeight = FontWeight.SemiBold,
                        fontFamily = FontFamily.Monospace,
                        color = indicatorColor,
                    )
                    Text(
                        text = if (hasPitch) String.format(Locale.US, "%.2f Hz", store.frame.frequencyHz) else "— Hz",
                        fontSize = TonusTokens.freqFont,
                        fontFamily = FontFamily.Monospace,
                        color = cs.onSurfaceVariant,
                    )
                    if (hasPitch && store.frame.targetFrequencyHz > 0f) {
                        Text(
                            text = String.format(Locale.US, "Target %.2f Hz", store.frame.targetFrequencyHz),
                            style = MaterialTheme.typography.labelSmall,
                            fontFamily = FontFamily.Monospace,
                            color = cs.onSurfaceVariant.copy(alpha = 0.72f),
                            maxLines = 1,
                            softWrap = false,
                        )
                    }
                }
            }

            // Pitch trail sparkline
            val trailGrid = cs.outlineVariant
            val samples = store.trail
            Canvas(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(TonusTokens.trailHeight)
                    .clip(RoundedCornerShape(TonusTokens.radiusSM))
                    .background(cs.surfaceContainerHighest.copy(alpha = 0.45f))
                    .border(TonusTokens.cardBorder, cs.outlineVariant.copy(alpha = 0.4f), RoundedCornerShape(TonusTokens.radiusSM)),
            ) {
                val midY = size.height * 0.5f
                drawLine(
                    color = trailGrid,
                    start = Offset(0f, midY),
                    end = Offset(size.width, midY),
                    strokeWidth = 1.dp.toPx(),
                    pathEffect = PathEffect.dashPathEffect(floatArrayOf(8f, 8f)),
                )
                if (samples.size > 1) {
                    val dx = size.width / (samples.size - 1).coerceAtLeast(1)
                    for (idx in 1 until samples.size) {
                        val prev = samples[idx - 1]
                        val curr = samples[idx]
                        val x1 = (idx - 1) * dx
                        val y1 = midY - TunerGaugeMath.needleNorm(prev.cents, hasSignal = true) * (midY - 6.dp.toPx())
                        val x2 = idx * dx
                        val y2 = midY - TunerGaugeMath.needleNorm(curr.cents, hasSignal = true) * (midY - 6.dp.toPx())
                        val segColor = TunerGaugeMath.pitchColor(curr.cents, tol, curr.inTune, extra)
                        drawLine(
                            color = segColor,
                            start = Offset(x1, y1),
                            end = Offset(x2, y2),
                            strokeWidth = TonusTokens.strokeMed.toPx(),
                            cap = StrokeCap.Round,
                        )
                    }
                }
            }

            // Footer actions (>= 48dp touch targets, >= 8dp gap, wraps cleanly for long locales/2x scale)
            FlowRow(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(TonusTokens.spaceSM),
                verticalArrangement = Arrangement.spacedBy(TonusTokens.spaceSM),
            ) {
                Button(
                    onClick = onToggleMic,
                    modifier = Modifier.heightIn(min = TonusTokens.touchMin),
                    colors = ButtonDefaults.buttonColors(
                        containerColor = if (store.micActive) cs.primary else cs.surfaceContainerHighest,
                        contentColor = if (store.micActive) cs.onPrimary else cs.onSurface,
                    ),
                ) {
                    Icon(
                        imageVector = if (store.micActive) Icons.Rounded.Mic else Icons.Rounded.MicOff,
                        contentDescription = null,
                        modifier = Modifier.size(TonusTokens.iconSmall),
                    )
                    Spacer(Modifier.width(TonusTokens.spaceXS))
                    Text(
                        text = if (store.micActive) store.t("tuner", "micOn", "Live") else store.t("tuner", "micOff", "Listen"),
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }

                OutlinedButton(
                    onClick = {
                        val preset = store.currentPreset ?: return@OutlinedButton
                        if (preset.strings.isNotEmpty()) {
                            val idx = store.selectedStringIndex.coerceIn(0, preset.strings.lastIndex)
                            if (TonusNative.isAvailable && TonusNative.isRunning()) {
                                TonusNative.triggerPluck(preset.strings[idx].midi, store.stringMaterial.code)
                            }
                            store.triggerHaptic()
                        }
                    },
                    modifier = Modifier.heightIn(min = TonusTokens.touchMin),
                ) {
                    Icon(
                        imageVector = Icons.AutoMirrored.Rounded.VolumeUp,
                        contentDescription = null,
                        modifier = Modifier.size(TonusTokens.iconSmall),
                    )
                    Spacer(Modifier.width(TonusTokens.spaceXS))
                    Text(
                        text = store.t("tuner", "playRef", "Tone"),
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
        }
    }
}
