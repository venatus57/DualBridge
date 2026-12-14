//! Party mode: players split into teams, each controller lit in its team's
//! color, with a scoreboard.
//!
//! Players are known by their controller's identity (phones too, once they
//! join). Teams are kept between sessions, scores too until reset.

use std::collections::BTreeMap;

use dualbridge_core::Rgb;
use serde::{Deserialize, Serialize};

pub const MIN_TEAMS: usize = 2;
pub const MAX_TEAMS: usize = 4;
/// Longest team name, in characters.
pub const MAX_NAME: usize = 24;

/// Team colors, picked to read well on a lightbar and apart from each other.
pub const TEAM_COLORS: [Rgb; MAX_TEAMS] = [
    Rgb::new(255, 24, 24), // red
    Rgb::new(0, 64, 255),  // blue
    Rgb::new(0, 220, 60),  // green
    Rgb::new(255, 190, 0), // yellow
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Team {
    /// Empty: the UI shows a default name ("Red team"...).
    pub name: String,
    pub color: Rgb,
    pub wins: u32,
}

impl Team {
    fn numbered(index: usize) -> Team {
        Team {
            name: String::new(),
            color: TEAM_COLORS[index % MAX_TEAMS],
            wins: 0,
        }
    }
}

impl Default for Team {
    fn default() -> Self {
        Team::numbered(0)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Party {
    /// Controllers show their team's color.
    pub enabled: bool,
    /// Between [`MIN_TEAMS`] and [`MAX_TEAMS`].
    pub teams: Vec<Team>,
    /// Team (index into `teams`) of each player, by identity. Players not
    /// listed have no team and keep their usual lighting.
    pub members: BTreeMap<String, usize>,
}

impl Default for Party {
    fn default() -> Self {
        Party {
            enabled: false,
            teams: (0..MIN_TEAMS).map(Team::numbered).collect(),
            members: BTreeMap::new(),
        }
    }
}

impl Party {
    /// The team of a player, if any.
    pub fn team_of(&self, identity: &str) -> Option<usize> {
        self.members
            .get(identity)
            .copied()
            .filter(|&t| t < self.teams.len())
    }

    /// The color a player's controller shows: its team's, while party mode
    /// is on.
    pub fn color_of(&self, identity: &str) -> Option<Rgb> {
        if !self.enabled {
            return None;
        }
        self.team_of(identity).map(|t| self.teams[t].color)
    }

    /// Restores the invariants after loading or editing: 2 to 4 teams, short
    /// names, members pointing at existing teams.
    pub fn normalize(&mut self) {
        self.teams.truncate(MAX_TEAMS);
        while self.teams.len() < MIN_TEAMS {
            self.teams.push(Team::numbered(self.teams.len()));
        }
        for team in &mut self.teams {
            let name = team.name.trim();
            team.name = name.chars().take(MAX_NAME).collect();
        }
        let n = self.teams.len();
        self.members.retain(|_, t| *t < n);
    }

    /// Changes the number of teams. New teams get the next default color;
    /// players of removed teams are left without a team.
    pub fn set_team_count(&mut self, count: usize) {
        let count = count.clamp(MIN_TEAMS, MAX_TEAMS);
        while self.teams.len() < count {
            let used: Vec<Rgb> = self.teams.iter().map(|t| t.color).collect();
            let color = TEAM_COLORS
                .iter()
                .copied()
                .find(|c| !used.contains(c))
                .unwrap_or(TEAM_COLORS[self.teams.len() % MAX_TEAMS]);
            self.teams.push(Team {
                color,
                ..Team::default()
            });
        }
        self.teams.truncate(count);
        self.normalize();
    }

    /// Splits `players` into the teams at random, as evenly as possible.
    /// `seed` drives the draw (the same seed gives the same teams).
    pub fn shuffle(&mut self, players: &[String], seed: u64) {
        let mut rng = SplitMix(seed);
        let mut order: Vec<&String> = players.iter().collect();
        // Fisher-Yates.
        for i in (1..order.len()).rev() {
            let j = (rng.next() % (i as u64 + 1)) as usize;
            order.swap(i, j);
        }
        // Which team gets the first player is random too, so with an odd
        // count the bigger team is not always the first one.
        let n = self.teams.len();
        let first = (rng.next() % n as u64) as usize;
        for (i, p) in order.into_iter().enumerate() {
            self.members.insert(p.clone(), (first + i) % n);
        }
    }

    /// Sets every team's score back to zero.
    pub fn reset_scores(&mut self) {
        for t in &mut self.teams {
            t.wins = 0;
        }
    }

    /// The preset color of a team ("red", "blue"...) when no other team
    /// shares it: a team without a name is called after it ("The Reds").
    pub fn color_word(&self, team: usize) -> Option<&'static str> {
        const WORDS: [&str; MAX_TEAMS] = ["red", "blue", "green", "yellow"];
        let color = self.teams.get(team)?.color;
        if self.teams.iter().filter(|t| t.color == color).count() != 1 {
            return None;
        }
        TEAM_COLORS
            .iter()
            .position(|&c| c == color)
            .map(|i| WORDS[i])
    }
}

/// Small, good-enough generator for a team draw (not for anything secret).
struct SplitMix(u64);

impl SplitMix {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}

/// A seed that changes on every call: the hasher's keys come from the
/// operating system, mixed with the time.
pub fn random_seed() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    if let Ok(d) = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
        h.write_u128(d.as_nanos());
    }
    h.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn players(n: usize) -> Vec<String> {
        (0..n).map(|i| format!("pad{i}")).collect()
    }

    #[test]
    fn teams_are_named_after_their_color() {
        let mut p = Party::default();
        assert_eq!(
            (p.color_word(0), p.color_word(1)),
            (Some("red"), Some("blue"))
        );
        assert_eq!(p.color_word(7), None);
        // Two teams of the same color: neither is "the Reds".
        p.teams[1].color = p.teams[0].color;
        assert_eq!((p.color_word(0), p.color_word(1)), (None, None));
        p.teams[1].color = Rgb::new(1, 2, 3);
        assert_eq!((p.color_word(0), p.color_word(1)), (Some("red"), None));
    }

    #[test]
    fn colors_follow_teams_only_when_enabled() {
        let mut p = Party::default();
        p.members.insert("a".into(), 1);
        assert_eq!(p.color_of("a"), None);
        p.enabled = true;
        assert_eq!(p.color_of("a"), Some(TEAM_COLORS[1]));
        assert_eq!(p.color_of("nobody"), None);
    }

    #[test]
    fn normalize_keeps_two_to_four_teams() {
        let mut p = Party {
            teams: vec![],
            ..Party::default()
        };
        p.members.insert("a".into(), 3);
        p.normalize();
        assert_eq!(p.teams.len(), 2);
        // A member of a team that doesn't exist loses it.
        assert!(p.members.is_empty());

        p.teams = (0..6).map(Team::numbered).collect();
        p.teams[0].name = format!("  {}  ", "x".repeat(40));
        p.normalize();
        assert_eq!(p.teams.len(), 4);
        assert_eq!(p.teams[0].name.len(), MAX_NAME);
    }

    #[test]
    fn team_count_changes() {
        let mut p = Party::default();
        p.members.insert("a".into(), 1);
        p.members.insert("b".into(), 0);
        p.set_team_count(4);
        assert_eq!(p.teams.len(), 4);
        // New teams take colors not used yet.
        let colors: Vec<Rgb> = p.teams.iter().map(|t| t.color).collect();
        assert_eq!(colors, TEAM_COLORS);
        p.set_team_count(1);
        assert_eq!(p.teams.len(), 2);
        p.members.insert("c".into(), 1);
        p.teams[1].color = TEAM_COLORS[3];
        p.set_team_count(3);
        // Red and yellow are taken: the new team gets blue.
        assert_eq!(p.teams[2].color, TEAM_COLORS[1]);
        p.members.insert("d".into(), 2);
        p.set_team_count(2);
        assert_eq!(p.team_of("d"), None);
        assert_eq!(p.team_of("a"), Some(1));
    }

    #[test]
    fn shuffle_is_even_and_random() {
        let mut p = Party::default();
        p.set_team_count(3);
        let all = players(7);
        p.shuffle(&all, 42);
        let mut sizes = [0; 3];
        for id in &all {
            sizes[p.team_of(id).unwrap()] += 1;
        }
        sizes.sort();
        assert_eq!(sizes, [2, 2, 3]);

        // Same seed, same teams; other seeds give other draws.
        let mut again = Party::default();
        again.set_team_count(3);
        again.shuffle(&all, 42);
        assert_eq!(again.members, p.members);
        let draws: std::collections::BTreeSet<_> = (0..20)
            .map(|seed| {
                let mut q = Party::default();
                q.shuffle(&all, seed);
                q.members
            })
            .collect();
        assert!(draws.len() > 10);
    }

    #[test]
    fn random_seeds_differ() {
        assert_ne!(random_seed(), random_seed());
    }

    #[test]
    fn old_settings_without_party_load() {
        let p: Party = serde_json::from_str("{}").unwrap();
        assert_eq!(p, Party::default());
        let p: Party =
            serde_json::from_str(r#"{"enabled":true,"teams":[{"color":{"r":1,"g":2,"b":3}}]}"#)
                .unwrap();
        assert!(p.enabled);
        assert_eq!(p.teams[0].color, Rgb::new(1, 2, 3));
        assert_eq!(p.teams[0].wins, 0);
    }
}
