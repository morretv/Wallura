//! Zeitregeln: Ruhezeiten, Tag/Nacht, Wechsel (Inventur 03, Abschnitt 5).

/// Ruhezeiten 22–7 Uhr (wallura.py:4061-4064).
pub fn in_quiet_hours(hour: u32) -> bool {
    !(7..22).contains(&hour)
}

/// Nacht-Wallpaper 20–7 Uhr (wallura.py:4086-4113).
pub fn night_active(hour: u32) -> bool {
    !(7..20).contains(&hour)
}

/// Automatischer Wechsel: aus, im Vollbild oder in Ruhezeiten nicht.
pub fn rotation_allowed(rotate_min: i64, hour: u32, fullscreen_active: bool) -> bool {
    rotate_min > 0 && !fullscreen_active && !in_quiet_hours(hour)
}

/// Anzeige des aktiven Ziels („Monitor 1“, „Alle Monitore“).
pub fn active_label(targets: &[usize], monitors: usize) -> String {
    if targets.len() == monitors && monitors > 0 {
        "Alle Monitore".into()
    } else if targets.len() == 1 {
        format!("Monitor {}", targets[0] + 1)
    } else if targets.is_empty() {
        String::new()
    } else {
        let list: Vec<String> = targets.iter().map(|i| (i + 1).to_string()).collect();
        format!("Monitor {}", list.join(", "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quiet_and_night_windows_match_230() {
        for hour in 0..7 {
            assert!(in_quiet_hours(hour));
            assert!(night_active(hour));
        }
        for hour in 7..20 {
            assert!(!in_quiet_hours(hour));
            assert!(!night_active(hour));
        }
        for hour in 20..22 {
            assert!(!in_quiet_hours(hour));
            assert!(night_active(hour));
        }
        for hour in 22..24 {
            assert!(in_quiet_hours(hour));
            assert!(night_active(hour));
        }
        assert!(in_quiet_hours(22));
        assert!(in_quiet_hours(23));
    }

    #[test]
    fn rotation_skips_fullscreen_quiet_and_off() {
        assert!(!rotation_allowed(0, 12, false));
        assert!(rotation_allowed(5, 12, false));
        assert!(!rotation_allowed(5, 12, true));
        assert!(!rotation_allowed(5, 23, false));
        assert!(!rotation_allowed(5, 6, false));
    }

    #[test]
    fn active_labels() {
        assert_eq!(active_label(&[0, 1], 2), "Alle Monitore");
        assert_eq!(active_label(&[1], 2), "Monitor 2");
        assert_eq!(active_label(&[0, 2], 3), "Monitor 1, 3");
        assert_eq!(active_label(&[], 2), "");
    }
}
