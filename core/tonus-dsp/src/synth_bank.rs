//! Pure-Rust `.tnbank` acoustic guitar multi-sample bank loader & interpolator.
//!
//! Format (`TNBANK01`, little-endian):
//! - Header (32 bytes):
//!   - `0..8`:   magic `b"TNBANK01"`
//!   - `8..10`:  version (`1u16`)
//!   - `10..11`: material (`0 = steel`, `1 = nylon`)
//!   - `11..12`: reserved (`0`)
//!   - `12..16`: sample_rate_hz (`u32`, typically `48000`)
//!   - `16..18`: zone_count (`u16`)
//!   - `18..20`: reserved2 (`0`)
//!   - `20..24`: total_payload_len (`u32`)
//!   - `24..28`: payload_crc32 (`u32`, IEEE 802.3 CRC-32 of payload)
//!   - `28..32`: reserved3 (`0`)
//! - Zone table (`zone_count * 24` bytes):
//!   - `0`:      midi_note (`u8`)
//!   - `1`:      vel_layer (`u8`)
//!   - `2`:      vel_min (`u8`, 0..=127)
//!   - `3`:      vel_max (`u8`, 0..=127)
//!   - `4..8`:   detected_root_hz (`f32`)
//!   - `8..12`:  peak_norm_gain (`f32`)
//!   - `12..16`: payload_offset (`u32`)
//!   - `16..20`: payload_len (`u32`)
//!   - `20..24`: expected_frames (`u32`)
//! - Payload: concatenated mono Ogg Vorbis streams decoded off-RT into one flat `Vec<i16>`.
//!
//! Zero `unsafe` code; zero heap allocation during RT zone lookup and interpolation.

use lewton::inside_ogg::OggStreamReader;
use std::io::Cursor;

pub const TNBANK_MAGIC: &[u8; 8] = b"TNBANK01";
pub const TNBANK_VERSION: u16 = 1;
const HEADER_LEN: usize = 32;
const ZONE_ENTRY_LEN: usize = 24;
const MAX_ZONES: usize = 256;
const MAX_TOTAL_SAMPLES: usize = 24_000_000; // ~48 MB i16 safety ceiling

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BankError {
    Truncated,
    BadMagic,
    UnsupportedVersion(u16),
    MaterialMismatch,
    UnsupportedSampleRate(u32),
    TooManyZones(u16),
    ChecksumMismatch,
    InvalidZoneBounds,
    DecodeFailed,
    EmptyBank,
    TooLarge,
}

impl std::fmt::Display for BankError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Truncated => write!(f, "tnbank truncated"),
            Self::BadMagic => write!(f, "invalid tnbank magic"),
            Self::UnsupportedVersion(v) => write!(f, "unsupported tnbank version {v}"),
            Self::MaterialMismatch => write!(f, "tnbank material mismatch"),
            Self::UnsupportedSampleRate(sr) => write!(f, "unsupported bank sample rate {sr}"),
            Self::TooManyZones(n) => write!(f, "too many zones in tnbank: {n}"),
            Self::ChecksumMismatch => write!(f, "tnbank payload crc32 mismatch"),
            Self::InvalidZoneBounds => write!(f, "invalid zone offset/length in tnbank"),
            Self::DecodeFailed => write!(f, "vorbis decode failed"),
            Self::EmptyBank => write!(f, "tnbank has zero zones"),
            Self::TooLarge => write!(f, "decoded tnbank exceeds memory limit"),
        }
    }
}

impl std::error::Error for BankError {}

#[derive(Clone, Copy, Debug)]
pub struct SampleZone {
    pub midi_note: u8,
    pub vel_layer: u8,
    pub vel_min: u8,
    pub vel_max: u8,
    pub detected_root_hz: f32,
    pub peak_norm_gain: f32,
    pub start_offset: usize,
    pub sample_len: usize,
    pub onset_start_frame: usize,
}

#[derive(Clone, Debug)]
pub struct SampleBank {
    pub material: u8,
    pub sample_rate_hz: u32,
    pub zones: Vec<SampleZone>,
    pub pcm: Vec<i16>,
}

/// Standard IEEE 802.3 CRC-32 used to detect corrupt `.tnbank` payloads on load.
pub fn crc32_ieee(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFF_u32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

#[inline]
fn read_u16_le(buf: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([buf[off], buf[off + 1]])
}

#[inline]
fn read_u32_le(buf: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]])
}

#[inline]
fn read_f32_le(buf: &[u8], off: usize) -> f32 {
    f32::from_le_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]])
}

#[derive(Clone, Copy, Debug)]
pub struct ZoneBlend {
    pub primary_idx: usize,
    pub secondary_idx: Option<usize>,
    pub w_primary: f32,
    pub w_secondary: f32,
}

impl SampleBank {
    /// Decode a `.tnbank` byte buffer off the real-time thread into one contiguous `Vec<i16>` slab.
    pub fn decode_tnbank(bytes: &[u8], expected_material: Option<u8>) -> Result<Self, BankError> {
        if bytes.len() < HEADER_LEN {
            return Err(BankError::Truncated);
        }
        if &bytes[0..8] != TNBANK_MAGIC {
            return Err(BankError::BadMagic);
        }
        let version = read_u16_le(bytes, 8);
        if version != TNBANK_VERSION {
            return Err(BankError::UnsupportedVersion(version));
        }
        let material = bytes[10];
        if material > 1 {
            return Err(BankError::MaterialMismatch);
        }
        if let Some(exp) = expected_material {
            if material != exp {
                return Err(BankError::MaterialMismatch);
            }
        }
        let sample_rate_hz = read_u32_le(bytes, 12);
        if !(22_050..=96_000).contains(&sample_rate_hz) {
            return Err(BankError::UnsupportedSampleRate(sample_rate_hz));
        }
        let zone_count = read_u16_le(bytes, 16);
        if zone_count == 0 {
            return Err(BankError::EmptyBank);
        }
        if (zone_count as usize) > MAX_ZONES {
            return Err(BankError::TooManyZones(zone_count));
        }
        let total_payload_len = read_u32_le(bytes, 20) as usize;
        let expected_crc = read_u32_le(bytes, 24);

        let table_len = (zone_count as usize)
            .checked_mul(ZONE_ENTRY_LEN)
            .ok_or(BankError::InvalidZoneBounds)?;
        let payload_start = HEADER_LEN
            .checked_add(table_len)
            .ok_or(BankError::InvalidZoneBounds)?;
        let payload_end = payload_start
            .checked_add(total_payload_len)
            .ok_or(BankError::Truncated)?;
        if bytes.len() < payload_end {
            return Err(BankError::Truncated);
        }

        let payload = &bytes[payload_start..payload_end];
        if crc32_ieee(payload) != expected_crc {
            return Err(BankError::ChecksumMismatch);
        }

        let mut total_expected_frames = 0usize;
        for i in 0..(zone_count as usize) {
            let entry_off = HEADER_LEN + i * ZONE_ENTRY_LEN;
            let expected_frames = read_u32_le(bytes, entry_off + 20) as usize;
            total_expected_frames = total_expected_frames
                .checked_add(expected_frames)
                .ok_or(BankError::TooLarge)?;
            if total_expected_frames > MAX_TOTAL_SAMPLES {
                return Err(BankError::TooLarge);
            }
        }

        let mut zones = Vec::with_capacity(zone_count as usize);
        let mut pcm = Vec::with_capacity(total_expected_frames.min(MAX_TOTAL_SAMPLES));

        for i in 0..(zone_count as usize) {
            let entry_off = HEADER_LEN + i * ZONE_ENTRY_LEN;
            let midi_note = bytes[entry_off];
            let vel_layer = bytes[entry_off + 1];
            let vel_min = bytes[entry_off + 2];
            let vel_max = bytes[entry_off + 3];
            let detected_root_hz = read_f32_le(bytes, entry_off + 4);
            let peak_norm_gain = read_f32_le(bytes, entry_off + 8);
            let z_off = read_u32_le(bytes, entry_off + 12) as usize;
            let z_len = read_u32_le(bytes, entry_off + 16) as usize;
            let expected_frames = read_u32_le(bytes, entry_off + 20) as usize;

            if !detected_root_hz.is_finite() || detected_root_hz < 20.0 || detected_root_hz > 4000.0 {
                return Err(BankError::InvalidZoneBounds);
            }
            let safe_gain = if peak_norm_gain.is_finite() && peak_norm_gain > 0.0 && peak_norm_gain <= 16.0 {
                peak_norm_gain
            } else {
                1.0
            };

            let z_end = z_off.checked_add(z_len).ok_or(BankError::InvalidZoneBounds)?;
            if z_end > payload.len() || z_len == 0 {
                return Err(BankError::InvalidZoneBounds);
            }
            let ogg_slice = &payload[z_off..z_end];
            let mut reader = OggStreamReader::new(Cursor::new(ogg_slice))
                .map_err(|_| BankError::DecodeFailed)?;
            let channels = reader.ident_hdr.audio_channels.max(1) as usize;
            let start_offset = pcm.len();
            let cap_frames = if expected_frames > 0 { expected_frames } else { MAX_TOTAL_SAMPLES };

            while let Some(packet) = reader.read_dec_packet_itl().map_err(|_| BankError::DecodeFailed)? {
                if channels == 1 {
                    for s in packet {
                        if pcm.len() - start_offset >= cap_frames {
                            break;
                        }
                        if pcm.len() >= MAX_TOTAL_SAMPLES {
                            return Err(BankError::TooLarge);
                        }
                        pcm.push(s);
                    }
                } else {
                    for frame in packet.chunks_exact(channels) {
                        if pcm.len() - start_offset >= cap_frames {
                            break;
                        }
                        if pcm.len() >= MAX_TOTAL_SAMPLES {
                            return Err(BankError::TooLarge);
                        }
                        let sum: i32 = frame.iter().map(|&v| v as i32).sum();
                        pcm.push((sum / channels as i32).clamp(i16::MIN as i32, i16::MAX as i32) as i16);
                    }
                }
                if pcm.len() - start_offset >= cap_frames {
                    break;
                }
            }

            let sample_len = pcm.len() - start_offset;
            if sample_len < 64 {
                return Err(BankError::DecodeFailed);
            }

            // Off-RT per-zone onset trim & layer loudness normalization so velocity-blended
            // strums never invert physical string arrival order or drop quiet high strings.
            const INV_I16: f32 = 1.0 / 32768.0;
            let zone_pcm = &pcm[start_offset..start_offset + sample_len];
            let mut peak_abs = 0.0_f32;
            for &s in zone_pcm {
                let a = (s as i32).unsigned_abs() as f32 * INV_I16;
                if a > peak_abs {
                    peak_abs = a;
                }
            }
            let onset_thresh = peak_abs * 0.10;
            let mut onset_idx = 0usize;
            if peak_abs > 1e-4 {
                for (j, &s) in zone_pcm.iter().enumerate() {
                    let a = (s as i32).unsigned_abs() as f32 * INV_I16;
                    if a >= onset_thresh {
                        onset_idx = j;
                        break;
                    }
                }
            }
            let backoff = ((sample_rate_hz as f64) * 0.0015).round() as usize;
            let raw_start = onset_idx.saturating_sub(backoff);
            let onset_start_frame = if sample_len.saturating_sub(raw_start) >= 64 {
                raw_start
            } else {
                0
            };

            let target_peak = if vel_layer == 0 { 0.55_f32 } else { 0.78_f32 };
            let norm_gain = if (safe_gain - 1.0).abs() > 1e-4 {
                safe_gain
            } else if peak_abs > 1e-4 {
                (target_peak / peak_abs).clamp(0.6, 3.2)
            } else {
                1.0
            };

            zones.push(SampleZone {
                midi_note,
                vel_layer,
                vel_min,
                vel_max,
                detected_root_hz,
                peak_norm_gain: norm_gain,
                start_offset,
                sample_len,
                onset_start_frame,
            });
        }

        Ok(Self {
            material,
            sample_rate_hz,
            zones,
            pcm,
        })
    }

    /// Select the nearest pitch zone (within `max_semitones`) and best matching velocity layer.
    /// Zero heap allocations.
    #[inline]
    pub fn select_zone(&self, target_midi_f: f64, velocity: f32, max_semitones: f64) -> Option<(usize, &SampleZone)> {
        if self.zones.is_empty() {
            return None;
        }
        let vel_u8 = (velocity.clamp(0.0, 1.0) * 127.0).round() as u8;

        // First find the closest MIDI pitch present in the bank.
        let mut best_dist = f64::INFINITY;
        let mut best_midi = 0u8;
        for z in &self.zones {
            let d = (target_midi_f - z.midi_note as f64).abs();
            if d < best_dist - 1e-6 {
                best_dist = d;
                best_midi = z.midi_note;
            }
        }
        if best_dist > max_semitones {
            return None;
        }

        // Among zones for `best_midi`, pick exact velocity window or nearest layer center.
        let mut chosen_idx: Option<usize> = None;
        let mut best_vel_dist = i32::MAX;
        for (idx, z) in self.zones.iter().enumerate() {
            if z.midi_note != best_midi {
                continue;
            }
            if vel_u8 >= z.vel_min && vel_u8 <= z.vel_max {
                return Some((idx, z));
            }
            let center = (z.vel_min as i32 + z.vel_max as i32) / 2;
            let vd = (vel_u8 as i32 - center).abs();
            if vd < best_vel_dist {
                best_vel_dist = vd;
                chosen_idx = Some(idx);
            }
        }
        chosen_idx.map(|idx| (idx, &self.zones[idx]))
    }

    /// Select a smooth velocity-layer crossfade pair (`Vel01Finger` ↔ `Vel03Pick`) for the closest
    /// pitch within `max_semitones`. Equal-power blend across `vel ∈ [0.42, 0.88]` avoids snapping
    /// medium-velocity strums harshly onto `Vel03Pick`. Zero heap allocations.
    #[inline]
    pub fn select_zone_blend(&self, target_midi_f: f64, velocity: f32, max_semitones: f64) -> Option<ZoneBlend> {
        if self.zones.is_empty() {
            return None;
        }
        let vel = if velocity.is_finite() { velocity.clamp(0.0, 1.0) } else { 0.65 };

        let mut best_dist = f64::INFINITY;
        let mut best_midi = 0u8;
        for z in &self.zones {
            let d = (target_midi_f - z.midi_note as f64).abs();
            if d < best_dist - 1e-6 {
                best_dist = d;
                best_midi = z.midi_note;
            }
        }
        if best_dist > max_semitones {
            return None;
        }

        let mut layer0: Option<usize> = None;
        let mut layer1: Option<usize> = None;
        for (idx, z) in self.zones.iter().enumerate() {
            if z.midi_note != best_midi {
                continue;
            }
            if z.vel_layer == 0 && layer0.is_none() {
                layer0 = Some(idx);
            } else if z.vel_layer == 1 && layer1.is_none() {
                layer1 = Some(idx);
            }
        }

        if let (Some(i0), Some(i1)) = (layer0, layer1) {
            const BLEND_LO: f32 = 0.42;
            const BLEND_HI: f32 = 0.88;
            if vel <= BLEND_LO {
                return Some(ZoneBlend {
                    primary_idx: i0,
                    secondary_idx: None,
                    w_primary: 1.0,
                    w_secondary: 0.0,
                });
            }
            if vel >= BLEND_HI {
                return Some(ZoneBlend {
                    primary_idx: i1,
                    secondary_idx: None,
                    w_primary: 1.0,
                    w_secondary: 0.0,
                });
            }
            let t = (vel - BLEND_LO) / (BLEND_HI - BLEND_LO);
            let angle = t * std::f32::consts::FRAC_PI_2;
            return Some(ZoneBlend {
                primary_idx: i0,
                secondary_idx: Some(i1),
                w_primary: angle.cos(),
                w_secondary: angle.sin(),
            });
        }

        self.select_zone(target_midi_f, vel, max_semitones).map(|(idx, _)| ZoneBlend {
            primary_idx: idx,
            secondary_idx: None,
            w_primary: 1.0,
            w_secondary: 0.0,
        })
    }

    /// 4-point cubic Hermite interpolation over `zone` at fractional sample position `phase`.
    /// Returns sample in `[-1.0, 1.0]`, zero allocations, zero bounds panics.
    #[inline]
    pub fn sample_cubic_hermite(&self, zone: &SampleZone, phase: f64) -> f32 {
        let len = zone.sample_len;
        if len == 0 || phase < 0.0 || phase >= (len as f64) {
            return 0.0;
        }
        let base = zone.start_offset;
        let i1 = phase.floor() as usize;
        if i1 >= len {
            return 0.0;
        }
        let frac = (phase - i1 as f64) as f32;

        let idx0 = i1.saturating_sub(1);
        let idx2 = (i1 + 1).min(len - 1);
        let idx3 = (i1 + 2).min(len - 1);

        const INV_I16: f32 = 1.0 / 32768.0;
        let y0 = self.pcm[base + idx0] as f32 * INV_I16;
        let y1 = self.pcm[base + i1] as f32 * INV_I16;
        let y2 = self.pcm[base + idx2] as f32 * INV_I16;
        let y3 = self.pcm[base + idx3] as f32 * INV_I16;

        // Catmull-Rom / 4-point cubic Hermite polynomial
        let c0 = y1;
        let c1 = 0.5 * (y2 - y0);
        let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
        let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
        ((c3 * frac + c2) * frac + c1) * frac + c0
    }
}
