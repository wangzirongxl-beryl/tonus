//! Pure music theory: A4 calibration, temperaments, enharmonic spelling, tunings,
//! chord solver, curated Guitar/Ukulele chord library, right-hand patterns, and progressions.

pub mod chord_library;
pub mod chords;
pub mod pattern_library;
pub mod pitch;
pub mod progressions;
pub mod spelling;
pub mod tunings;

#[cfg(test)]
mod tests {
    use super::chords::solve_chords;
    use super::pitch::{midi_to_freq_hz, Temperament};
    use super::spelling::spell_note;

    #[test]
    fn temperaments_strictly_monotonic_and_a4_exact() {
        let temps = [
            Temperament::Equal,
            Temperament::Just,
            Temperament::Pythagorean,
            Temperament::Meantone,
            Temperament::Sweetened,
        ];
        for t in temps {
            let a4 = midi_to_freq_hz(69, 440_000, t);
            if t == Temperament::Sweetened {
                let err_c = (1200.0 * (a4 / 440.0).log2()).abs();
                assert!(err_c <= 2.1, "Sweetened A4 offset unexpected: {a4} ({err_c}c)");
            } else {
                assert!((a4 - 440.0).abs() < 1e-6, "A4 mismatch for {t:?}: {a4}");
            }
            let mut prev = 0.0;
            for midi in 23..=88 {
                let f = midi_to_freq_hz(midi, 440_000, t);
                assert!(f > prev, "non-monotonic at {midi} for {t:?}");
                prev = f;
            }
        }
    }

    #[test]
    fn spelling_context_and_overrides() {
        assert_eq!(spell_note(49, 0, 0, true), "Db");  // Eb Standard -> flats
        assert_eq!(spell_note(49, 0, 0, false), "C#"); // Standard -> sharps
        assert_eq!(spell_note(49, 1, -3, true), "C#"); // Explicit sharps override
        assert_eq!(spell_note(49, 2, 2, false), "Db"); // Explicit flats override
    }

    #[test]
    fn chord_solver_standard_capo_and_ukulele() {
        let c_std = solve_chords(0, 0, 0, 4, &[40, 45, 50, 55, 59, 64], 5);
        assert!(!c_std.is_empty());
        assert!(c_std.iter().all(|v| v.frets[..6].iter().any(|&f| f >= 0)));

        let c_capo2 = solve_chords(0, 0, 2, 4, &[40, 45, 50, 55, 59, 64], 5);
        assert!(!c_capo2.is_empty());
        for v in &c_capo2 {
            for &f in &v.frets[..6] {
                assert!(f == -1 || f >= 2, "fret {f} behind capo 2");
            }
        }

        let g_uke = solve_chords(7, 0, 0, 4, &[67, 60, 64, 69], 3);
        assert!(!g_uke.is_empty());

        let bm_capo2 = solve_chords(11, 1, 2, 4, &[40, 45, 50, 55, 59, 64], 6);
        assert!(!bm_capo2.is_empty());
        assert_eq!(
            &bm_capo2[0].frets[..6],
            &[-1, 2, 4, 4, 3, 2],
            "Capo 2 Bm should rank the canonical Am-shape [-1,2,4,4,3,2] first"
        );
        for (r, q, max_primary_base) in [(0, 0, 1), (0, 1, 3), (0, 4, 3), (0, 12, 3)] {
            let vs = super::chord_library::query_chords(super::chord_library::ChordInstrument::GuitarStandard, r, q, -1);
            assert!(!vs.is_empty());
            assert!(
                vs[0].base_fret <= max_primary_base,
                "Expected low-fret primary voicing for ({r},{q}), got base_fret={} frets={:?}",
                vs[0].base_fret,
                &vs[0].frets[..6]
            );
            assert!(
                vs.iter().all(|v| !(v.style == super::chord_library::VoicingStyle::Easy && v.base_fret >= 5)),
                "No voicing at >= 5fr may be labeled Easy for ({r},{q})"
            );
        }
    }
}
