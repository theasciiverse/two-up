//! The rules: two pennies, a ring of players, and matchsticks for stakes.
//! They follow the New South Wales rules (see README.md for the sources).

/// Matches everybody starts the night with, and what a loan brings.
pub const START: i32 = 20;
pub const LOAN: i32 = 5;
/// Throws that count before the ring closes.
pub const THROWS: i32 = 30;
/// Heads in a row before the spinner may take the center.
pub const RUN: u32 = 3;
/// The most a side bet or a first stake in the center can be.
pub const LIMIT: i32 = 20;
/// Players around the ring; the first is the person at the keyboard.
pub const PLAYERS: usize = 5;

/// A small random number generator (xorshift64*).
#[derive(Clone)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        // Neighboring seeds must not give neighboring nights.
        let mixed = (seed ^ 0x9E37_79B9_7F4A_7C15).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        Self((mixed ^ (mixed >> 31)).max(1))
    }

    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    pub fn below(&mut self, n: usize) -> usize {
        ((self.next() >> 33) as usize) % n.max(1)
    }

    pub fn chance(&mut self, part: f32) -> bool {
        (self.below(10_000) as f32) < part * 10_000.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Heads,
    Tails,
}

/// How the two pennies lie.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Throw(pub Side, pub Side);

impl Throw {
    /// Heads, tails, or nothing for odds.
    pub fn pair(self) -> Option<Side> {
        (self.0 == self.1).then_some(self.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bet {
    pub side: Side,
    pub amount: i32,
    /// The player who took the other side.
    pub with: usize,
}

/// What a throw did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Outcome {
    pub pair: Option<Side>,
    /// Won or lost by the person on this throw. The center counts as lost
    /// when it is lost, and as won only when it is taken.
    pub gain: i32,
    /// The spinner threw tails and gives up the kip.
    pub over: bool,
}

pub struct Night {
    pub purse: i32,
    pub loans: i32,
    pub throws: i32,
    pub spinner: usize,
    /// Heads in a row by this spinner.
    pub run: u32,
    pub best_run: u32,
    /// The spinner's matches in the center. They double with every heads.
    pub center: i32,
    pub bet: Option<Bet>,
    /// The latest results, newest last; nothing stands for odds.
    pub past: Vec<Option<Side>>,
    pub rng: Rng,
}

impl Night {
    pub fn new(seed: u64) -> Self {
        let mut night = Self {
            purse: START,
            loans: 0,
            throws: THROWS,
            spinner: PLAYERS - 1,
            run: 0,
            best_run: 0,
            center: 0,
            bet: None,
            past: Vec::new(),
            rng: Rng::new(seed),
        };
        night.other_spinner();
        night
    }

    pub fn yours(&self) -> bool {
        self.spinner == 0
    }

    fn other_spinner(&mut self) {
        self.center = 1 + self.rng.below(4) as i32;
    }

    /// The person takes the kip with a stake in the center.
    pub fn stake(&mut self, amount: i32) {
        let amount = amount.clamp(1, self.purse.min(LIMIT));
        self.purse -= amount;
        self.center = amount;
    }

    /// A bet at even money with another player, not the spinner.
    pub fn side_bet(&mut self, side: Side, amount: i32) {
        let amount = amount.clamp(1, self.purse.min(LIMIT));
        let mut with = 1 + self.rng.below(PLAYERS - 1);
        if with == self.spinner {
            with = with % (PLAYERS - 1) + 1;
        }
        self.purse -= amount;
        self.bet = Some(Bet { side, amount, with });
    }

    /// Two fair pennies. Nothing else in the game has a say in how they fall.
    pub fn toss(&mut self) -> Throw {
        let bits = self.rng.next() >> 40;
        let side = |bit: u64| {
            if bit & 1 == 1 {
                Side::Heads
            } else {
                Side::Tails
            }
        };
        Throw(side(bits), side(bits >> 1))
    }

    /// Settles a throw that counts.
    pub fn settle(&mut self, throw: Throw) -> Outcome {
        self.throws -= 1;
        let pair = throw.pair();
        self.past.push(pair);
        let Some(side) = pair else {
            return Outcome {
                pair,
                gain: 0,
                over: false,
            };
        };
        let mut gain = 0;
        if let Some(bet) = self.bet.take() {
            if bet.side == side {
                self.purse += bet.amount * 2;
                gain = bet.amount;
            } else {
                gain = -bet.amount;
            }
        }
        if side == Side::Heads {
            self.run += 1;
            self.center *= 2;
            if self.yours() {
                self.best_run = self.best_run.max(self.run);
            }
            return Outcome {
                pair,
                gain,
                over: false,
            };
        }
        if self.yours() {
            // What was put in; the doubling was never in the purse.
            gain -= self.center >> self.run;
        }
        self.center = 0;
        Outcome {
            pair,
            gain,
            over: true,
        }
    }

    pub fn may_take(&self) -> bool {
        self.run >= RUN && self.center > 0
    }

    /// The spinner tosses the kip: takes the center and is done.
    pub fn take(&mut self) -> i32 {
        let taken = std::mem::take(&mut self.center);
        if self.yours() {
            self.purse += taken;
        }
        taken
    }

    /// The kip goes to the next player around the ring.
    pub fn pass_kip(&mut self) {
        self.spinner = (self.spinner + 1) % PLAYERS;
        self.run = 0;
        self.center = 0;
        if !self.yours() {
            self.other_spinner();
        }
    }

    /// The ring closes when nothing of the person's is still in play.
    pub fn over(&self) -> bool {
        self.throws <= 0 && self.bet.is_none() && !(self.yours() && self.center > 0)
    }

    /// The boxer lends a few matches to a player who has none.
    pub fn loan(&mut self) -> bool {
        let broke = self.purse <= 0 && self.bet.is_none() && !(self.yours() && self.center > 0);
        if broke {
            self.purse += LOAN;
            self.loans += 1;
        }
        broke
    }

    /// Matches at the end, loans paid back.
    pub fn result(&self) -> i32 {
        self.purse - self.loans * LOAN
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Side::{Heads, Tails};

    fn spinning(stake: i32) -> Night {
        let mut night = Night::new(1);
        night.pass_kip();
        assert!(night.yours());
        night.stake(stake);
        night
    }

    #[test]
    fn the_center_doubles_and_can_be_taken_after_three_heads() {
        let mut night = spinning(2);
        for center in [4, 8, 16] {
            assert!(!night.may_take());
            let outcome = night.settle(Throw(Heads, Heads));
            assert_eq!((night.center, outcome.over), (center, false));
        }
        assert!(night.may_take());
        assert_eq!(night.take(), 16);
        assert_eq!(night.purse, START - 2 + 16);
    }

    #[test]
    fn tails_lose_the_center_and_the_kip() {
        let mut night = spinning(3);
        night.settle(Throw(Heads, Heads));
        let outcome = night.settle(Throw(Tails, Tails));
        assert_eq!((outcome.gain, outcome.over), (-3, true));
        assert_eq!((night.purse, night.center), (START - 3, 0));
    }

    #[test]
    fn odds_change_nothing_but_the_hour() {
        let mut night = spinning(3);
        let outcome = night.settle(Throw(Heads, Tails));
        assert_eq!((outcome.pair, outcome.gain, outcome.over), (None, 0, false));
        assert_eq!((night.center, night.run, night.throws), (3, 0, THROWS - 1));
    }

    #[test]
    fn side_bets_pay_even_money_and_wait_through_odds() {
        for (side, purse) in [(Heads, START + 5), (Tails, START - 5)] {
            let mut night = Night::new(7);
            night.side_bet(side, 5);
            assert_ne!(night.bet.unwrap().with, night.spinner);
            night.settle(Throw(Tails, Heads));
            assert!(night.bet.is_some());
            night.settle(Throw(Heads, Heads));
            assert_eq!((night.purse, night.bet), (purse, None));
        }
    }

    #[test]
    fn bets_are_never_with_the_spinner_or_oneself() {
        let mut night = Night::new(3);
        for _ in 0..300 {
            night.purse = 50;
            if !night.yours() {
                night.side_bet(Heads, 1);
                let with = night.bet.take().unwrap().with;
                assert!(with != 0 && with != night.spinner && with < PLAYERS);
            }
            night.pass_kip();
        }
    }

    #[test]
    fn the_night_ends_only_when_nothing_is_in_play() {
        let mut night = spinning(1);
        night.throws = 1;
        night.settle(Throw(Heads, Heads));
        assert!(!night.over());
        night.settle(Throw(Tails, Tails));
        assert!(night.over());
    }

    #[test]
    fn a_loan_is_paid_back() {
        let mut night = spinning(20);
        assert!(!night.loan(), "matches in the center are not lost yet");
        night.settle(Throw(Tails, Tails));
        assert!(night.loan() && !night.loan());
        assert_eq!((night.purse, night.result()), (LOAN, 0));
    }

    #[test]
    fn the_pennies_are_fair() {
        let mut night = Night::new(42);
        let mut count = [0; 3];
        for _ in 0..40_000 {
            count[match night.toss().pair() {
                Some(Heads) => 0,
                Some(Tails) => 1,
                None => 2,
            }] += 1;
        }
        assert!((9_600..10_400).contains(&count[0]), "{count:?}");
        assert!((9_600..10_400).contains(&count[1]), "{count:?}");
    }
}
