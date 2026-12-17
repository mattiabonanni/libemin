use chrono::{Datelike, Days, NaiveDate, Weekday};

pub const DAY_TARGET_MINUTES: i32 = 480;

#[derive(Debug, Clone, PartialEq)]
pub struct Permesso {
    pub date: NaiveDate,
    pub start: i32,
    pub end: i32,
    pub whole_day: bool,
    pub tipo: String,
}

impl Permesso {
    pub fn minutes(&self) -> i32 {
        if self.whole_day {
            DAY_TARGET_MINUTES
        } else {
            self.end - self.start
        }
    }
}

/// Gregorian Easter (Meeus/Jones/Butcher).
pub fn easter_sunday(year: i32) -> NaiveDate {
    let a = year % 19;
    let b = year / 100;
    let c = year % 100;
    let d = b / 4;
    let e = b % 4;
    let f = (b + 8) / 25;
    let g = (b - f + 1) / 3;
    let h = (19 * a + b - d - g + 15) % 30;
    let i = c / 4;
    let k = c % 4;
    let l = (32 + 2 * e + 2 * i - h - k) % 7;
    let m = (a + 11 * h + 22 * l) / 451;
    let month = (h + l - 7 * m + 114) / 31;
    let day = (h + l - 7 * m + 114) % 31 + 1;
    NaiveDate::from_ymd_opt(year, month as u32, day as u32).unwrap()
}

pub fn is_working_day(date: NaiveDate) -> bool {
    if matches!(date.weekday(), Weekday::Sat | Weekday::Sun) {
        return false;
    }
    let fixed = [
        (1, 1),
        (1, 6),
        (4, 25),
        (5, 1),
        (6, 2),
        (8, 15),
        (10, 4),
        (11, 1),
        (12, 8),
        (12, 25),
        (12, 26),
    ];
    let easter_monday = easter_sunday(date.year()) + Days::new(1);
    !(fixed.contains(&(date.month(), date.day())) || date == easter_monday)
}

fn overlap(a: (i32, i32), b: (i32, i32)) -> Option<(i32, i32)> {
    let (s, e) = (a.0.max(b.0), a.1.min(b.1));
    (s < e).then_some((s, e))
}

fn sum(slots: &[(i32, i32)]) -> i32 {
    slots.iter().map(|(s, e)| e - s).sum()
}

pub fn compute_badge_slots(defaults: &[(i32, i32)], permessi: &[Permesso]) -> Vec<(i32, i32)> {
    if permessi.iter().any(|p| p.whole_day) {
        return Vec::new();
    }
    let mut slots = defaults.to_vec();
    for p in permessi {
        slots = slots
            .into_iter()
            .flat_map(|(s, e)| [(s, e.min(p.start)), (s.max(p.end), e)])
            .filter(|(s, e)| s < e)
            .collect();
    }
    slots.sort();
    let permessi_total: i32 = permessi.iter().map(Permesso::minutes).sum();
    let mut excess = sum(&slots) + permessi_total - DAY_TARGET_MINUTES;
    while excess > 0 {
        let Some((s, e)) = slots.pop() else { break };
        if e - s > excess {
            slots.push((s, e - excess));
            break;
        }
        excess -= e - s;
    }
    slots
}

pub fn validate_day(slots: &[(i32, i32)], permessi: &[Permesso]) -> Result<(), String> {
    if slots.iter().any(|&(start, end)| start >= end) {
        return Err("l'inizio deve precedere la fine".to_owned());
    }
    let mut sorted = slots.to_vec();
    sorted.sort();
    if sorted.windows(2).any(|w| w[1].0 < w[0].1) {
        return Err("fasce sovrapposte".to_owned());
    }
    let overlaps = slots.iter().any(|&slot| {
        permessi.iter().any(|p| {
            if p.whole_day {
                true
            } else {
                overlap(slot, (p.start, p.end)).is_some()
            }
        })
    });
    if overlaps {
        return Err("si sovrappone al permesso".to_owned());
    }
    if sum(slots) + permessi.iter().map(Permesso::minutes).sum::<i32>() > DAY_TARGET_MINUTES {
        return Err("supera le 8 ore".to_owned());
    }
    Ok(())
}

pub fn check_day(date: NaiveDate, badges: &[(i32, i32)], permessi: &[Permesso]) -> Vec<String> {
    let wd = match date.weekday() {
        Weekday::Mon => "Lu",
        Weekday::Tue => "Ma",
        Weekday::Wed => "Me",
        Weekday::Thu => "Gi",
        Weekday::Fri => "Ve",
        Weekday::Sat => "Sa",
        Weekday::Sun => "Do",
    };
    let label = format!("{wd} {}", date.format("%d/%m/%Y"));
    let mut out = Vec::new();
    for &b in badges {
        if b.0 >= b.1 {
            continue; // badge aperto: nessun minuto, nessuna sovrapposizione
        }
        for p in permessi {
            let range = if p.whole_day {
                Some(b)
            } else {
                overlap(b, (p.start, p.end))
            };
            if let Some((s, e)) = range {
                out.push(format!(
                    "{label}: sovrapposizione {}–{}",
                    format_minutes(s),
                    format_minutes(e)
                ));
            }
        }
    }
    let badge_total = sum(badges);
    let permessi_total: i32 = permessi.iter().map(Permesso::minutes).sum();
    if badge_total + permessi_total < DAY_TARGET_MINUTES {
        out.push(format!(
            "{label}: {} (badge {} + permessi {})",
            format_minutes(badge_total + permessi_total),
            format_minutes(badge_total),
            format_minutes(permessi_total)
        ));
    }
    out
}

pub fn format_minutes(m: i32) -> String {
    format!("{:02}:{:02}", m / 60, m % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%d/%m/%Y").unwrap()
    }
    fn t(s: &str) -> i32 {
        let (h, m) = s.split_once(':').unwrap();
        h.parse::<i32>().unwrap() * 60 + m.parse::<i32>().unwrap()
    }
    fn p(date: NaiveDate, start: &str, end: &str) -> Permesso {
        Permesso {
            date,
            start: t(start),
            end: t(end),
            whole_day: false,
            tipo: "ROL".to_owned(),
        }
    }
    fn whole(date: NaiveDate) -> Permesso {
        Permesso {
            date,
            start: 0,
            end: 0,
            whole_day: true,
            tipo: "FERIE".to_owned(),
        }
    }
    fn def() -> [(i32, i32); 2] {
        [(t("09:00"), t("13:00")), (t("14:00"), t("18:00"))]
    }

    #[test]
    fn easter_dates() {
        assert_eq!(easter_sunday(2025), d("20/04/2025"));
        assert_eq!(easter_sunday(2026), d("05/04/2026"));
        assert_eq!(easter_sunday(2027), d("28/03/2027"));
    }
    #[test]
    fn working_days() {
        assert!(!is_working_day(d("06/04/2026"))); // Easter Monday
        assert!(!is_working_day(d("01/01/2027")));
        assert!(!is_working_day(d("06/01/2027")));
        assert!(!is_working_day(d("04/10/2027"))); // San Francesco, Monday
        assert!(is_working_day(d("05/10/2027")));
        assert!(!is_working_day(d("08/12/2026")));
        assert!(!is_working_day(d("19/12/2026"))); // Saturday
        assert!(is_working_day(d("17/12/2026")));
    }
    #[test]
    fn slots_around_permessi() {
        let day = d("17/12/2026");
        let def = def();
        assert_eq!(compute_badge_slots(&def, &[]), def.to_vec());
        assert_eq!(
            compute_badge_slots(&def, &[p(day, "10:00", "11:00")]),
            vec![
                (t("09:00"), t("10:00")),
                (t("11:00"), t("13:00")),
                (t("14:00"), t("18:00"))
            ]
        );
        assert_eq!(
            compute_badge_slots(&def, &[p(day, "09:00", "13:00")]),
            vec![(t("14:00"), t("18:00"))]
        );
        assert_eq!(
            compute_badge_slots(&def, &[p(day, "09:00", "13:00"), p(day, "14:00", "18:00")]),
            vec![]
        );
        assert_eq!(
            compute_badge_slots(&def, &[p(day, "08:00", "16:00")]),
            vec![]
        );
        assert_eq!(
            compute_badge_slots(&def, &[p(day, "15:00", "17:00")]),
            vec![
                (t("09:00"), t("13:00")),
                (t("14:00"), t("15:00")),
                (t("17:00"), t("18:00"))
            ]
        );
        assert_eq!(compute_badge_slots(&def, &[whole(day)]), vec![]);
    }
    #[test]
    fn slots_exact_minutes() {
        let s = compute_badge_slots(&def(), &[p(d("17/12/2026"), "10:15", "11:45")]);
        assert_eq!(
            s,
            vec![
                (t("09:00"), t("10:15")),
                (t("11:45"), t("13:00")),
                (t("14:00"), t("18:00"))
            ]
        );
        // badge 390 + permesso 90 = 480
    }
    #[test]
    fn validate_rejects_overlap_and_excess() {
        let day = d("17/12/2026");
        assert!(validate_day(&[(t("09:00"), t("10:00"))], &[p(day, "10:00", "11:00")]).is_ok());
        assert!(
            validate_day(&[(t("09:00"), t("10:30"))], &[p(day, "10:00", "11:00")])
                .unwrap_err()
                .contains("sovrappone")
        );
        assert!(
            validate_day(&def(), &[p(day, "18:00", "19:00")])
                .unwrap_err()
                .contains("8 ore")
        );
        assert!(
            validate_day(&[(t("09:00"), t("10:00"))], &[whole(day)])
                .unwrap_err()
                .contains("sovrappone")
        );
    }
    #[test]
    fn validate_rejects_reversed_and_overlapping_slots() {
        let day = d("17/12/2026");
        assert!(
            validate_day(&[(t("13:00"), t("09:00"))], &[p(day, "10:00", "11:00")])
                .unwrap_err()
                .contains("precedere")
        );
        let mut slots = def().to_vec();
        slots.push((t("18:00"), t("19:00")));
        slots.push((t("19:00"), t("18:00")));
        assert!(validate_day(&slots, &[p(day, "10:00", "11:00")]).is_err());
        assert!(
            validate_day(&[(t("09:00"), t("11:00")), (t("10:00"), t("12:00"))], &[])
                .unwrap_err()
                .contains("fasce sovrapposte")
        );
        assert!(validate_day(&[(t("09:00"), t("11:00")), (t("11:00"), t("12:00"))], &[]).is_ok());
    }
    #[test]
    fn zero_length_badge_counts_nothing() {
        let day = d("22/12/2026");
        assert_eq!(
            check_day(day, &[(540, 540)], &[whole(day)]),
            Vec::<String>::new()
        );
    }
    #[test]
    fn month_check_messages() {
        let day = d("22/12/2026"); // Tuesday
        assert_eq!(
            check_day(
                day,
                &[(t("14:00"), t("18:00"))],
                &[p(day, "09:00", "11:00")]
            ),
            vec!["Ma 22/12/2026: 06:00 (badge 04:00 + permessi 02:00)".to_owned()]
        );
        assert_eq!(check_day(day, &def(), &[]), Vec::<String>::new());
        assert_eq!(
            check_day(
                day,
                &[(t("09:00"), t("13:00"))],
                &[p(day, "08:00", "16:00")]
            ),
            vec!["Ma 22/12/2026: sovrapposizione 09:00–13:00".to_owned()]
        );
    }
}
