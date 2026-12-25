//! Speed by day and hour: which profile's limits apply now.

use chrono::{Datelike, Timelike};
use serde::{Deserialize, Serialize};

use crate::Engine;
use crate::config::Profile;

/// Use `profile` on `days` from `from` to `to`; a `to` before `from` is the next day's.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Rule {
    pub profile: String,
    /// 1 = Monday … 7 = Sunday; none = every day.
    #[serde(default)]
    pub days: Vec<u8>,
    /// "HH:MM", in the computer's time zone.
    pub from: String,
    pub to: String,
}

/// Minutes since midnight of "HH:MM".
fn minutes(t: &str) -> Option<u32> {
    let (h, m) = t.trim().split_once(':')?;
    let (h, m): (u32, u32) = (h.parse().ok()?, m.parse().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

impl Rule {
    pub fn valid(&self) -> bool {
        minutes(&self.from).is_some()
            && minutes(&self.to).is_some()
            && self.days.iter().all(|d| (1..=7).contains(d))
    }

    fn covers(&self, day: u8, now: u32) -> bool {
        let (Some(from), Some(to)) = (minutes(&self.from), minutes(&self.to)) else {
            return false;
        };
        let on = |d: u8| self.days.is_empty() || self.days.contains(&d);
        let yesterday = if day == 1 { 7 } else { day - 1 };
        if from < to {
            on(day) && (from..to).contains(&now)
        } else {
            // Past midnight, or the whole day round when both are the same.
            (on(day) && now >= from) || (on(yesterday) && now < to)
        }
    }
}

/// The profile of the first rule that applies.
fn due(rules: &[Rule], profiles: &[Profile], day: u8, now: u32) -> Option<Profile> {
    rules
        .iter()
        .filter(|r| r.covers(day, now))
        .find_map(|r| profiles.iter().find(|p| p.name == r.profile))
        .cloned()
}

/// The time here, "HH:MM": in a container it is often not the user's.
pub fn clock() -> String {
    chrono::Local::now().format("%H:%M").to_string()
}

impl Engine {
    /// The limits in force: the schedule's now, else those in the settings.
    pub(crate) fn limits(&self) -> Profile {
        let scheduled = self.state().scheduled.clone();
        scheduled.unwrap_or_else(|| self.cfg().limits())
    }

    pub(crate) fn apply_limits(&self) {
        let l = self.limits();
        self.up_limit.set_rate(u64::from(l.max_upload_kbps) * 1024);
        self.down_limit
            .set_rate(u64::from(l.max_download_kbps) * 1024);
    }

    /// Changes the limits when the schedule says so. Between its changes, a profile the
    /// user picks by hand stays.
    pub(crate) fn follow_schedule(&self) {
        let now = chrono::Local::now();
        let due = {
            let c = self.cfg();
            let day = now.weekday().number_from_monday() as u8;
            let minute = now.hour() * 60 + now.minute();
            due(&c.schedule, &c.profiles, day, minute)
        };
        {
            let mut st = self.state();
            if st.schedule_due == due {
                return;
            }
            st.schedule_due.clone_from(&due);
            st.scheduled.clone_from(&due);
        }
        self.apply_limits();
        self.log(
            "info",
            match due {
                Some(p) => format!("Schedule: using the profile {}", p.name),
                None => "Schedule: back to the usual limits".into(),
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_rule_that_covers_the_moment_wins() {
        let rule = |profile: &str, days: &[u8], from: &str, to: &str| Rule {
            profile: profile.into(),
            days: days.into(),
            from: from.into(),
            to: to.into(),
        };
        let profile = |name: &str| Profile {
            name: name.into(),
            ..crate::Config::default().limits()
        };
        let profiles = [profile("Night"), profile("Work")];
        let rules = [
            rule("Gone", &[], "00:00", "00:00"),
            rule("Night", &[5], "23:00", "07:30"),
            rule("Work", &[1, 2, 3, 4, 5], "07:00", "15:00"),
        ];
        let at = |day, h: u32, m: u32| due(&rules, &profiles, day, h * 60 + m).map(|p| p.name);
        assert_eq!(at(5, 23, 0).as_deref(), Some("Night"));
        assert_eq!(at(6, 7, 29).as_deref(), Some("Night"), "Friday's night");
        assert_eq!(at(6, 7, 30), None);
        assert_eq!(at(5, 7, 0).as_deref(), Some("Work"));
        assert_eq!(at(5, 15, 0), None);
        assert_eq!(at(7, 23, 30), None);
        // Sunday's night reaches into Monday.
        assert!(rule("", &[7], "22:00", "06:00").covers(1, 60));
        assert!(rule("", &[], "08:00", "08:00").covers(3, 0), "all day");
        assert!(!rule("", &[], "24:00", "08:00").valid());
        assert!(!rule("", &[8], "20:00", "08:00").valid());
    }
}
