//! Dynamic chord voicing solver with capo, `base_fret`, stretch, and contiguous barre checks.
//! Decision predicates mirror the formally proved Rattle `music_theory` contract.

pub const MAX_CHORD_STRINGS: usize = 8;

/// Proved Rattle contract (`INV_CHORD_VOICING_SOUNDNESS`).
#[inline]
pub fn voicing_fret_in_window(fret: u64, is_muted: bool, capo_fret: u64, base_fret: u64) -> bool {
    if is_muted {
        return true;
    }
    if fret < capo_fret { return false; }
    let rel = fret - capo_fret;
    if rel == 0 {
        true
    } else if base_fret <= 1 {
        rel <= 4
    } else {
        rel >= base_fret && rel <= base_fret + 4
    }
}

/// Proved Rattle contract (`INV_CHORD_VOICING_SOUNDNESS`).
#[inline]
pub fn voicing_stretch_ok(min_fretted: u64, max_fretted: u64, max_stretch: u64, has_fretted: bool) -> bool {
    if !has_fretted {
        return true;
    }
    if max_fretted < min_fretted {
        return false;
    }
    (max_fretted - min_fretted) <= max_stretch
}

/// Proved Rattle contract (`INV_CHORD_VOICING_SOUNDNESS`).
#[inline]
pub fn barre_string_ok(in_barre_span: bool, string_muted: bool, string_fret: u64, barre_fret: u64) -> bool {
    if !in_barre_span {
        return true;
    }
    !string_muted && string_fret >= barre_fret
}

#[derive(Clone, Copy, Debug)]
pub struct ChordVoicing {
    pub frets: [i8; MAX_CHORD_STRINGS],
    pub fingers: [u8; MAX_CHORD_STRINGS],
    pub base_fret: u8,
    pub barre_fret: u8,
    pub barre_from_string: u8,
    pub barre_to_string: u8,
    pub num_strings: u8,
    pub rank_score: u32,
}

pub fn chord_intervals(quality: u8) -> (&'static [i32], &'static [i32]) {
    // Returns (all_intervals, required_intervals)
    match quality {
        0 => (&[0, 4, 7], &[0, 4]),             // major
        1 => (&[0, 3, 7], &[0, 3]),             // minor
        2 => (&[0, 4, 7, 10], &[0, 4, 10]),     // dom7
        3 => (&[0, 4, 7, 11], &[0, 4, 11]),     // maj7
        4 => (&[0, 3, 7, 10], &[0, 3, 10]),     // min7
        5 => (&[0, 5, 7], &[0, 5, 7]),          // sus4
        6 => (&[0, 4, 7, 2], &[0, 4, 2]),       // add9
        7 => (&[0, 2, 7], &[0, 2, 7]),          // sus2
        8 => (&[0, 3, 6], &[0, 3, 6]),          // dim
        9 => (&[0, 4, 8], &[0, 4, 8]),          // aug
        10 => (&[0, 7], &[0, 7]),               // power 5
        11 => (&[0, 4, 7, 9], &[0, 4, 9]),      // major 6
        12 => (&[0, 3, 7, 9], &[0, 3, 9]),      // minor 6
        _ => (&[0, 4, 7], &[0, 4]),
    }
}

/// Try to assign ergonomic non-colliding left-hand fingers (`0` = open/mute, `1..=4` = index..pinky).
/// Barre strings matching `barre_fret` inside `barre_from..=barre_to` receive finger `1`;
/// remaining fretted strings are sorted by `(fret ASC, string_index ASC)` and assigned
/// strictly distinct fingers sequentially. Returns `None` if more fingers are required than
/// the hand has available (`3` with barre, `4` without).
pub fn try_assign_ergonomic_fingers(
    frets: &[i8; MAX_CHORD_STRINGS],
    num_strings: usize,
    capo: i32,
    barre_fret: u8,
    barre_from: u8,
    barre_to: u8,
) -> Option<[u8; MAX_CHORD_STRINGS]> {
    let mut fingers = [0u8; MAX_CHORD_STRINGS];
    let mut remaining: [(i8, usize); MAX_CHORD_STRINGS] = [(0, 0); MAX_CHORD_STRINGS];
    let mut rem_len = 0usize;
    let n = num_strings.min(MAX_CHORD_STRINGS);

    for (i, &f) in frets.iter().take(n).enumerate() {
        if f < 0 || (f as i32) <= capo {
            fingers[i] = 0;
        } else if barre_fret > 0
            && f == barre_fret as i8
            && i >= barre_from as usize
            && i <= barre_to as usize
        {
            fingers[i] = 1;
        } else {
            remaining[rem_len] = (f, i);
            rem_len += 1;
        }
    }

    let max_avail = if barre_fret > 0 { 3usize } else { 4usize };
    if rem_len > max_avail {
        return None;
    }

    // Insertion sort by (fret ASC, string_index ASC) — zero heap alloc.
    for i in 1..rem_len {
        let key = remaining[i];
        let mut j = i;
        while j > 0 && remaining[j - 1] > key {
            remaining[j] = remaining[j - 1];
            j -= 1;
        }
        remaining[j] = key;
    }

    let mut next_f: u8 = if barre_fret > 0 { 2 } else { 1 };
    for &(_, str_idx) in remaining.iter().take(rem_len) {
        fingers[str_idx] = next_f;
        next_f += 1;
    }
    Some(fingers)
}

/// Assign ergonomic non-colliding left-hand fingers (`0` = open/mute, `1..=4` = index..pinky).
/// Never overloads finger `4` onto two strings/frets; returns all zeroes if unplayable.
pub fn assign_ergonomic_fingers(
    frets: &[i8; MAX_CHORD_STRINGS],
    num_strings: usize,
    capo: i32,
    barre_fret: u8,
    barre_from: u8,
    barre_to: u8,
) -> [u8; MAX_CHORD_STRINGS] {
    try_assign_ergonomic_fingers(frets, num_strings, capo, barre_fret, barre_from, barre_to)
        .unwrap_or([0u8; MAX_CHORD_STRINGS])
}

/// Validate a solver-produced `ChordVoicing` against pitch-class soundness, capo window,
/// stretch, contiguous barre, and strictly non-colliding finger invariants.
pub fn is_solver_voicing_valid(
    v: &ChordVoicing,
    open_midis: &[i32],
    root_pc: u8,
    quality: u8,
    capo_fret: u8,
    max_stretch: u8,
) -> bool {
    let n = (v.num_strings as usize).min(MAX_CHORD_STRINGS);
    if n < 3 || n > open_midis.len() {
        return false;
    }
    let root = (root_pc % 12) as i32;
    let capo = capo_fret.min(12) as i32;
    let span = max_stretch.clamp(2, 5) as u64;
    let (all_iv, req_iv) = chord_intervals(quality);
    let mut allowed_mask = 0u16;
    let mut req_mask = 0u16;
    for &iv in all_iv {
        allowed_mask |= 1u16 << ((root + iv).rem_euclid(12));
    }
    for &iv in req_iv {
        req_mask |= 1u16 << ((root + iv).rem_euclid(12));
    }

    let mut sounding_mask = 0u16;
    let mut min_rel = i32::MAX;
    let mut max_rel = 0i32;
    let mut has_fretted = false;
    let mut seen_s = false;
    let mut ended_s = false;
    let mut finger_fret = [-1i8; 5];

    for s in 0..n {
        let f = v.frets[s];
        let fg = v.fingers[s];
        if f < 0 {
            if fg != 0 {
                return false;
            }
            if seen_s {
                ended_s = true;
            }
            continue;
        }
        if ended_s || (f as i32) < capo {
            return false;
        }
        seen_s = true;
        if !voicing_fret_in_window(f as u64, false, capo as u64, v.base_fret as u64) {
            return false;
        }
        let pc = (open_midis[s] + f as i32).rem_euclid(12);
        if (allowed_mask & (1u16 << pc)) == 0 {
            return false;
        }
        sounding_mask |= 1u16 << pc;

        let rel = f as i32 - capo;
        if rel == 0 {
            if fg != 0 {
                return false;
            }
        } else {
            if !(1..=4).contains(&fg) {
                return false;
            }
            has_fretted = true;
            min_rel = min_rel.min(rel);
            max_rel = max_rel.max(rel);
            let is_barre_str = v.barre_fret > 0
                && f == v.barre_fret as i8
                && s >= v.barre_from_string as usize
                && s <= v.barre_to_string as usize;
            if is_barre_str {
                if fg != 1 {
                    return false;
                }
            } else {
                if finger_fret[fg as usize] >= 0 {
                    return false;
                }
                finger_fret[fg as usize] = f;
            }
        }
    }

    if (sounding_mask & req_mask) != req_mask {
        return false;
    }
    if has_fretted && !voicing_stretch_ok(min_rel as u64, max_rel as u64, span, true) {
        return false;
    }
    if v.barre_fret > 0 {
        if v.barre_fret as i32 <= capo || v.barre_from_string >= v.barre_to_string || v.barre_to_string as usize >= n {
            return false;
        }
        for s in (v.barre_from_string as usize)..=(v.barre_to_string as usize) {
            let sf = v.frets[s];
            if !barre_string_ok(true, sf < 0, sf.max(0) as u64, v.barre_fret as u64) {
                return false;
            }
            if sf == v.barre_fret as i8 && v.fingers[s] != 1 {
                return false;
            }
        }
    }
    true
}

/// Solve ranked playable chord voicings for any tuning (4..8 strings) and capo (0..12).
pub fn solve_chords(
    root_pc: u8,
    quality: u8,
    capo_fret: u8,
    max_stretch: u8,
    open_midis: &[i32],
    max_out: usize,
) -> Vec<ChordVoicing> {
    let n = open_midis.len().min(MAX_CHORD_STRINGS);
    if n < 3 || max_out == 0 {
        return Vec::new();
    }
    let root = (root_pc % 12) as i32;
    let (all_iv, req_iv) = chord_intervals(quality);
    let mut allowed_mask = 0u16;
    let mut req_mask = 0u16;
    for &iv in all_iv {
        allowed_mask |= 1u16 << ((root + iv).rem_euclid(12));
    }
    for &iv in req_iv {
        req_mask |= 1u16 << ((root + iv).rem_euclid(12));
    }
    let span = max_stretch.clamp(2, 5) as i32;
    let capo = capo_fret.min(12) as i32;

    let mut results: Vec<ChordVoicing> = Vec::new();
    let mut cur = [-1i8; MAX_CHORD_STRINGS];

    // Precompute candidate frets per string for a given position window
    fn search(
        s: usize,
        n: usize,
        candidates: &[Vec<i8>],
        open_midis: &[i32],
        cur: &mut [i8; MAX_CHORD_STRINGS],
        req_mask: u16,
        capo: i32,
        span: i32,
        base_fret: u8,
        root: i32,
        quality: u8,
        out: &mut Vec<ChordVoicing>,
    ) {
        if s == n {
            let mut sounding_mask = 0u16;
            let mut min_f = i32::MAX;
            let mut max_f = 0i32;
            let mut has_fretted = false;
            let mut open_count = 0u32;
            let mut muted_count = 0u32;
            let mut bass_pc = -1i32;
            let mut has_internal_mute = false;
            let mut seen_sounding = false;
            for (i, &f) in cur.iter().take(n).enumerate() {
                if f < 0 {
                    muted_count += 1;
                    if seen_sounding { has_internal_mute = true; }
                    continue;
                }
                seen_sounding = true;
                let pc = (open_midis[i] + f as i32).rem_euclid(12);
                if bass_pc < 0 { bass_pc = pc; }
                sounding_mask |= 1u16 << pc;
                let rel = f as i32 - capo;
                if rel == 0 {
                    open_count += 1;
                } else {
                    has_fretted = true;
                    min_f = min_f.min(rel);
                    max_f = max_f.max(rel);
                }
            }
            if has_internal_mute || (sounding_mask & req_mask) != req_mask {
                return;
            }
            if has_fretted && !voicing_stretch_ok(min_f as u64, max_f as u64, span as u64, true) {
                return;
            }
            for &f in cur.iter().take(n) {
                if f >= 0 && !voicing_fret_in_window(f as u64, false, capo as u64, base_fret as u64) {
                    return;
                }
            }
            // Detect valid contiguous barre whenever >= 2 strings share min_f and no muted/lower string sits in span
            let mut barre_fret = 0u8;
            let mut barre_from = 0u8;
            let mut barre_to = 0u8;
            if has_fretted {
                let target_abs = (capo + min_f) as i8;
                let mut first = None;
                let mut last = 0usize;
                let mut hits = 0usize;
                for (i, &f) in cur.iter().take(n).enumerate() {
                    if f == target_abs {
                        if first.is_none() { first = Some(i); }
                        last = i;
                        hits += 1;
                    }
                }
                if let Some(f_idx) = first {
                    let valid_barre = hits >= 2 && f_idx < last && (f_idx..=last).all(|idx| {
                        let sf = cur[idx];
                        barre_string_ok(true, sf < 0, sf.max(0) as u64, target_abs as u64)
                    });
                    if valid_barre {
                        barre_fret = target_abs as u8;
                        barre_from = f_idx as u8;
                        barre_to = last as u8;
                    }
                }
            }
            // Ergonomic strictly non-colliding finger assignment (reject unplayable >4-finger shapes)
            let Some(fingers) = try_assign_ergonomic_fingers(cur, n, capo, barre_fret, barre_from, barre_to) else {
                return;
            };
            // Ranking: favor root in bass, open strings, compact low-neck reach, minimal muting
            let bass_bonus = if bass_pc == root { 400 } else { 0 };
            let open_bonus = open_count * 60;
            let mute_penalty = muted_count * 50;
            let pos_penalty = (base_fret.saturating_sub(1) as u32) * 35;
            let reach_penalty = if has_fretted { (max_f as u32) * 20 } else { 0 };
            let stretch_penalty = if has_fretted { ((max_f - min_f).max(0) as u32) * 22 } else { 0 };
            let score = (1000u32 + bass_bonus + open_bonus)
                .saturating_sub(mute_penalty + pos_penalty + reach_penalty + stretch_penalty);
            let voicing = ChordVoicing {
                frets: *cur,
                fingers,
                base_fret,
                barre_fret,
                barre_from_string: barre_from,
                barre_to_string: barre_to,
                num_strings: n as u8,
                rank_score: score,
            };
            if is_solver_voicing_valid(&voicing, open_midis, root as u8, quality, capo as u8, span as u8) {
                out.push(voicing);
            }
            return;
        }
        for &cand in &candidates[s] {
            cur[s] = cand;
            search(s + 1, n, candidates, open_midis, cur, req_mask, capo, span, base_fret, root, quality, out);
            if out.len() >= 256 {
                return;
            }
        }
    }

    // Search open window (base_fret=1) then movable windows up to relative fret 8
    for base_fret in 1u8..=8 {
        let lo_rel = if base_fret == 1 { 1 } else { base_fret as i32 };
        let hi_rel = if base_fret == 1 { 4 } else { base_fret as i32 + 3 };
        let mut cands: Vec<Vec<i8>> = Vec::with_capacity(n);
        for &om in open_midis.iter().take(n) {
            let mut list = Vec::with_capacity(5);
            // Open / capo string if chord tone
            let capo_pc = (om + capo).rem_euclid(12);
            if (allowed_mask & (1u16 << capo_pc)) != 0 {
                list.push(capo as i8);
            }
            for rel in lo_rel..=hi_rel {
                let abs_f = capo + rel;
                let pc = (om + abs_f).rem_euclid(12);
                if (allowed_mask & (1u16 << pc)) != 0 {
                    list.push(abs_f as i8);
                }
            }
            list.push(-1); // muted allowed
            cands.push(list);
        }
        search(0, n, &cands, open_midis, &mut cur, req_mask, capo, span, base_fret, root, quality, &mut results);
    }

    results.sort_by(|a, b| b.rank_score.cmp(&a.rank_score).then_with(|| a.base_fret.cmp(&b.base_fret)));
    results.dedup_by(|a, b| a.frets[..n] == b.frets[..n]);
    results.truncate(max_out);
    results
}
