//! Strongly typed identifiers shared by the whole core.

/// Identifies a seat (human or AI) in a game. Stable for the whole game.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PlayerId(pub u8);

/// Identifies a team. In the launch mode every player is alone on their own team.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TeamId(pub u8);

impl PlayerId {
    /// The team a player belongs to when each player stands alone.
    pub const fn solo_team(self) -> TeamId {
        TeamId(self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_order_by_value() {
        assert!(PlayerId(1) < PlayerId(2));
        assert_eq!(PlayerId(3).solo_team(), TeamId(3));
    }
}
