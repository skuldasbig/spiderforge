//! Rekord, Siege und Niederlagen einer Schwierigkeit.

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Statistics {
    pub high_score: i32,
    pub wins: i32,
    pub losses: i32,
    /// die längsten Serien
    pub most_wins: i32,
    pub most_losses: i32,
    /// die laufende Serie
    pub streak: i32,
    pub winning: bool,
}

impl Statistics {
    pub(crate) fn count(&mut self, won: bool) {
        self.streak = if self.winning == won { self.streak.saturating_add(1) } else { 1 };
        self.winning = won;
        let (total, most) =
            if won { (&mut self.wins, &mut self.most_wins) } else { (&mut self.losses, &mut self.most_losses) };
        *total = total.saturating_add(1);
        *most = (*most).max(self.streak);
    }

    /// In Prozent, abgeschnitten. 29 von 100 sind 28, wie im Original.
    pub fn win_rate(&self) -> i32 {
        if self.wins <= 0 {
            return 0;
        }
        (f64::from(self.wins) / (f64::from(self.wins) + f64::from(self.losses)) * 100.0) as i32
    }
}
