//! The evening: whose turn it is, what is asked, and what is shown.

use crossterm::event::KeyCode;
use log::{debug, info};

use crate::game::{LIMIT, LOAN, Night, RUN, Side, THROWS, Throw};
use crate::paint::{Canvas, Colours, Grid};
use crate::scene::{self, FLIGHT, LANDING, Scene};
use crate::sound::Noise;
use crate::texts::{self, PLACES};

const PANEL: usize = 6;
const INK: [u8; 3] = [240, 230, 210];
const DIM: [u8; 3] = [158, 144, 126];
const GOLD: [u8; 3] = [255, 200, 104];
const DARK: [u8; 3] = [28, 22, 22];
const SHEET: [u8; 3] = [52, 40, 36];
const SIGN: [u8; 3] = [244, 230, 196];
/// The bright part of the throw's marker, and a full sweep in seconds.
const GOOD: [f32; 2] = [0.5, 0.86];
const SWEEP: f32 = 1.25;
/// Seconds the view stays on the pennies after the call.
const LINGER: f32 = 1.5;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    Title,
    /// Take the kip?
    Offer,
    /// How much in the center?
    Stake,
    /// Heads or tails, while another spins.
    Bet,
    /// The marker runs; Space throws.
    Aim,
    Flight {
        power: f32,
        barred: bool,
        throw: Throw,
    },
    Landing {
        throw: Throw,
    },
    /// Something has been said; Space goes on.
    Told,
    /// Three heads or more: take it or go on?
    Take,
    End,
}

#[derive(Clone, Copy, PartialEq)]
enum Over {
    Help,
    About,
    Leave,
}

pub struct App {
    phase: Phase,
    over: Option<Over>,
    /// Seconds since the start, and since the phase began.
    time: f32,
    since: f32,
    pub place: usize,
    night: Night,
    pub best: [Option<i32>; 4],
    record: bool,
    choice: usize,
    amount: i32,
    /// The ringkeeper's words, and what they mean for the player.
    call: String,
    note: String,
    chat: usize,
    cheer: f32,
    /// The pennies just thrown, still lying there.
    lying: Option<Throw>,
    knocks: usize,
    seed: u64,
    pub muted: bool,
    pub quit: bool,
    pub changed: bool,
    pub noises: Vec<(Noise, f32)>,
}

impl App {
    pub fn new(seed: u64, best: [Option<i32>; 4], muted: bool) -> Self {
        Self {
            phase: Phase::Title,
            over: None,
            time: 0.0,
            since: 0.0,
            place: 0,
            night: Night::new(seed),
            best,
            record: false,
            choice: 0,
            amount: 2,
            call: String::new(),
            note: String::new(),
            chat: 0,
            cheer: 0.0,
            lying: None,
            knocks: 0,
            seed,
            muted,
            quit: false,
            changed: false,
            noises: Vec::new(),
        }
    }

    /// Whether pictures should come fast.
    pub fn lively(&self) -> bool {
        matches!(
            self.phase,
            Phase::Aim | Phase::Flight { .. } | Phase::Landing { .. }
        ) || self.cheer > 0.02
    }

    fn go(&mut self, phase: Phase) {
        debug!(
            "{:?} to {phase:?}, purse {}, center {}, run {}, throws {}",
            self.phase, self.night.purse, self.night.center, self.night.run, self.night.throws
        );
        self.phase = phase;
        self.since = 0.0;
    }

    fn name(&self, player: usize) -> &'static str {
        if player == 0 {
            "You"
        } else {
            PLACES[self.place].players[player - 1]
        }
    }

    pub fn start(&mut self, place: usize) {
        self.place = place;
        self.seed = self
            .seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.night = Night::new(self.seed);
        self.record = false;
        self.cheer = 0.0;
        self.call = format!("\"{}\"", "Gather round! Who's got a match to spare?");
        self.note = PLACES[place].line.into();
        self.next_turn();
    }

    /// Before a throw: a new spinner or the same one, and the player's say.
    fn next_turn(&mut self) {
        self.chat = self.night.rng.below(texts::CHATTER.len());
        if self.night.over() {
            let result = self.night.result();
            self.record = self.best[self.place].is_none_or(|best| result > best);
            if self.record {
                self.best[self.place] = Some(result);
                self.changed = true;
            }
            info!("the night ends with {result}");
            self.go(Phase::End);
            return;
        }
        if self.night.loan() {
            self.call = "\"Cleaned out? Here, have a few of mine.\"".into();
            self.note = format!("The boxer lends you {LOAN} matches, to be paid back at closing.");
        }
        self.amount = self.amount.clamp(1, self.most());
        if self.night.yours() {
            if self.night.center > 0 {
                self.go(if self.night.may_take() {
                    Phase::Take
                } else {
                    Phase::Aim
                });
            } else {
                self.go(Phase::Offer);
            }
            self.choice = 0;
        } else if self.night.bet.is_some() {
            self.throw(1.0, false);
        } else {
            self.choice = self.choice.min(2);
            self.go(Phase::Bet);
        }
    }

    /// After a landing the view stays on the pennies for a moment.
    fn close(&self) -> bool {
        self.phase == Phase::Told && self.lying.is_some() && self.since < LINGER
    }

    fn most(&self) -> i32 {
        self.night.purse.clamp(1, LIMIT)
    }

    fn throw(&mut self, power: f32, barred: bool) {
        // Barred throws are called before the pennies land: no result.
        let throw = if barred {
            Throw(Side::Heads, Side::Tails)
        } else {
            self.night.toss()
        };
        self.knocks = 0;
        self.lying = None;
        self.noises.push((Noise::Toss, 1.0));
        self.go(Phase::Flight {
            power,
            barred,
            throw,
        });
    }

    pub fn tick(&mut self, dt: f32) {
        self.time += dt;
        if self.over.is_some() {
            return;
        }
        self.since += dt;
        if !self.close() {
            self.cheer = (self.cheer - dt * 0.4).max(0.0);
        }
        match self.phase {
            Phase::Flight { barred, throw, .. } if self.since >= FLIGHT => {
                if barred {
                    self.go(Phase::Told);
                } else {
                    self.go(Phase::Landing { throw });
                }
            }
            Phase::Landing { throw } => {
                let knocks = [0.32, 0.44, 0.76, 0.88, 1.02];
                while self.knocks < knocks.len() && self.since >= knocks[self.knocks] {
                    self.noises
                        .push((Noise::Clink, 1.0 / (1.0 + self.knocks as f32 * 0.7)));
                    self.knocks += 1;
                }
                if self.since >= LANDING + 0.35 {
                    self.settle(throw);
                }
            }
            _ => {}
        }
    }

    fn settle(&mut self, throw: Throw) {
        let (yours, stake) = (self.night.yours(), self.night.center);
        let had = self.night.bet;
        let outcome = self.night.settle(throw);
        info!("{throw:?}: {outcome:?}");
        self.lying = Some(throw);
        self.call = match outcome.pair {
            None => "\"Odds! One of each. Throw again!\"".into(),
            Some(Side::Heads) => texts::heads(self.night.run).into(),
            Some(Side::Tails) => "\"Tails! Two crosses! The kip moves on.\"".into(),
        };
        let run = self.night.run;
        self.note = match (outcome.pair, yours, had) {
            (None, _, None) => "Nothing changes hands.".into(),
            (None, _, Some(_)) => "Your bet stays down for the next throw.".into(),
            (Some(Side::Heads), true, _) if run < RUN => {
                let more = if RUN - run == 1 {
                    "One more".into()
                } else {
                    format!("{} more", RUN - run)
                };
                format!(
                    "{stake} becomes {} in the center! {more}, and you may take it.",
                    self.night.center
                )
            }
            (Some(Side::Heads), true, _) => {
                format!(
                    "{stake} becomes {} in the center, and it's yours for the taking!",
                    self.night.center
                )
            }
            (Some(Side::Tails), true, _) => {
                format!("There goes the center, all {stake} of it. Well thrown, though!")
            }
            (_, _, Some(bet)) if outcome.gain > 0 => {
                format!("You win {} from {}!", bet.amount, self.name(bet.with))
            }
            (_, _, Some(bet)) => format!("{} takes your {}.", self.name(bet.with), bet.amount),
            (Some(Side::Heads), ..) => format!("{} keeps the kip.", self.name(self.night.spinner)),
            (Some(Side::Tails), ..) => {
                format!("{} hands over the kip.", self.name(self.night.spinner))
            }
        };
        let good = outcome.gain > 0 || (yours && outcome.pair == Some(Side::Heads));
        if good {
            self.cheer = 1.0;
            self.noises
                .push((Noise::Cheer, 0.5 + 0.12 * run.min(4) as f32));
        } else if outcome.gain < 0 {
            self.noises.push((Noise::Groan, 0.7));
        } else if outcome.pair == Some(Side::Heads) {
            self.cheer = 0.5;
            self.noises.push((Noise::Cheer, 0.3));
        }
        if outcome.over {
            self.night.pass_kip();
        } else if !yours && self.night.may_take() && self.night.rng.chance(0.5) {
            let taken = self.night.take();
            self.note += &format!(
                " {} tosses the kip and pockets {taken}!",
                self.name(self.night.spinner)
            );
            self.night.pass_kip();
        }
        self.go(Phase::Told);
    }

    pub fn key(&mut self, code: KeyCode) {
        debug!("key {code:?} in {:?}", self.phase);
        let letter = match code {
            KeyCode::Char(c) => c.to_ascii_lowercase(),
            _ => '\0',
        };
        let go = code == KeyCode::Enter || letter == ' ';
        if letter == 'm' {
            self.muted = !self.muted;
            return;
        }
        if let Some(over) = self.over {
            match (over, letter) {
                (Over::Leave, 'q' | 'y') => {
                    self.over = None;
                    self.go(Phase::Title);
                }
                _ => self.over = None,
            }
            return;
        }
        match letter {
            '?' => {
                self.over = Some(Over::Help);
                return;
            }
            'i' => {
                self.over = Some(Over::About);
                return;
            }
            _ => {}
        }
        if letter == 'q' || code == KeyCode::Esc {
            match self.phase {
                Phase::Title => self.quit = true,
                Phase::End => self.go(Phase::Title),
                _ => self.over = Some(Over::Leave),
            }
            return;
        }
        let step = match code {
            KeyCode::Left => -1,
            KeyCode::Right => 1,
            _ => 0,
        };
        let change: i32 = match (code, letter) {
            (KeyCode::Up, _) | (_, '+' | '=') => 1,
            (KeyCode::Down, _) | (_, '-') => -1,
            (KeyCode::PageUp, _) => 5,
            (KeyCode::PageDown, _) => -5,
            _ => 0,
        };
        if step != 0 || change != 0 {
            self.noises.push((Noise::Tick, 1.0));
        }
        let turn =
            |choice: usize, count: usize| (choice as i32 + step).rem_euclid(count as i32) as usize;
        match self.phase {
            Phase::Title => {
                self.place = (self.place as i32 + step + change.signum()).rem_euclid(4) as usize;
                if let Some(place) = letter.to_digit(10).filter(|n| (1..=4).contains(n)) {
                    self.place = place as usize - 1;
                }
                if go {
                    self.start(self.place);
                }
            }
            Phase::Offer => {
                self.choice = turn(self.choice, 2);
                if letter == 'n' || (go && self.choice == 1) {
                    self.night.pass_kip();
                    self.call = format!("\"{} has the kip!\"", self.name(self.night.spinner));
                    self.note = "You let it go by this time.".into();
                    self.next_turn();
                } else if go || letter == 'y' {
                    self.go(Phase::Stake);
                }
            }
            Phase::Stake => {
                self.amount = (self.amount + change + step).clamp(1, self.most());
                if go {
                    self.night.stake(self.amount);
                    self.call = "\"The center is set! Come in, spinner!\"".into();
                    self.note = format!(
                        "{} in the center, and covered. Three heads in a row to go!",
                        self.amount
                    );
                    self.go(Phase::Aim);
                }
            }
            Phase::Bet => {
                self.choice = match letter {
                    'h' => 0,
                    't' => 1,
                    's' => 2,
                    _ => turn(self.choice, 3),
                };
                self.amount = (self.amount + change).clamp(1, self.most());
                if go {
                    if self.choice < 2 {
                        let side = [Side::Heads, Side::Tails][self.choice];
                        self.night.side_bet(side, self.amount);
                    }
                    self.throw(1.0, false);
                }
            }
            Phase::Aim if go => {
                let power = self.marker();
                let barred = !(GOOD[0]..=GOOD[1]).contains(&power);
                if barred {
                    let low = power < GOOD[0];
                    self.call = if low {
                        "\"Barred! Too low!\""
                    } else {
                        "\"No spin! Out of the ring!\""
                    }
                    .into();
                    self.note = "It doesn't count. Take a breath and throw again.".into();
                }
                self.throw(
                    if barred {
                        (power * 0.75).max(0.16)
                    } else {
                        1.0
                    },
                    barred,
                );
            }
            Phase::Flight { barred, throw, .. } if go && self.since > 0.3 => {
                if barred {
                    self.go(Phase::Told);
                } else {
                    self.go(Phase::Landing { throw });
                }
            }
            Phase::Landing { .. } if go && self.since > 0.3 => self.since = self.since.max(LANDING),
            Phase::Told if go => self.next_turn(),
            Phase::Take => {
                self.choice = turn(self.choice, 2);
                if letter == 't' || (go && self.choice == 0) {
                    let taken = self.night.take();
                    self.call = "\"The spinner tosses the kip! Fair play!\"".into();
                    self.note = format!("{taken} matches, all yours!");
                    self.cheer = 1.0;
                    self.noises.push((Noise::Cheer, 1.0));
                    self.night.pass_kip();
                    self.lying = None;
                    self.go(Phase::Told);
                } else if go || letter == 'k' {
                    self.call = "\"Still spinning! Come in, spinner!\"".into();
                    self.note = format!("All {} stay in the center.", self.night.center);
                    self.go(Phase::Aim);
                }
            }
            Phase::End if go => self.start(self.place),
            _ => {}
        }
    }

    /// Where the throw's marker is: up and down, 0 to 1.
    fn marker(&self) -> f32 {
        let part = (self.since / SWEEP).rem_euclid(2.0);
        if part < 1.0 { part } else { 2.0 - part }
    }

    fn scene(&self) -> Scene {
        let t = self.since;
        let mut scene = Scene {
            place: self.place,
            time: self.time,
            up: 0.0,
            spinner: self.night.spinner,
            arm: 0.0,
            cheer: self.cheer,
            pennies: scene::flight(0.0, 1.0).0,
            close: false,
            plain: false,
        };
        match self.phase {
            Phase::Flight { power, .. } => {
                (scene.pennies, scene.up) = scene::flight(t, power);
                scene.arm = (t * 9.0).min(1.0) * (1.0 - (t - 0.7).clamp(0.0, 1.0));
            }
            Phase::Landing { throw } => {
                scene.close = true;
                scene.pennies = scene::landing(t, throw, self.night.throws as u32);
            }
            Phase::Told if self.close() => {
                scene.close = true;
                // Seen as they fell, before the throw was counted.
                let throw = self.lying.unwrap_or(Throw(Side::Heads, Side::Heads));
                scene.pennies = scene::landing(LANDING + t, throw, self.night.throws as u32 + 1);
            }
            Phase::Title => {
                // The pennies go up now and then by themselves.
                let t = (self.time + 1.0) % 7.0;
                if t < FLIGHT {
                    scene.pennies = scene::flight(t, 0.42).0;
                    scene.arm = (t * 9.0).min(1.0) * (1.0 - (t - 0.7).clamp(0.0, 1.0));
                }
            }
            _ => {}
        }
        scene
    }

    pub fn draw(&self, cols: usize, rows: usize, colours: Colours) -> Grid {
        let mut grid = Grid::new(cols, rows, colours);
        if cols < 60 || rows < 20 {
            grid.text(1, 1, "Two-up needs a window of", INK, None, false);
            grid.text(1, 2, "at least 60 by 20 characters.", INK, None, false);
            return grid;
        }
        let high = rows - PANEL - 1;
        let mut canvas = Canvas::new(cols, high);
        let mut scene = self.scene();
        scene.plain = colours == Colours::None;
        scene.draw(&mut canvas);
        grid.picture(&canvas, 1);
        grid.fill(0, 1, DARK);
        grid.fill(rows - PANEL, PANEL, DARK);
        let base = (rows - PANEL) as i32;
        match self.phase {
            Phase::Title => self.title(&mut grid, base),
            Phase::End => self.end(&mut grid, base),
            _ => self.table(&mut grid, base),
        }
        match self.over {
            Some(Over::Help) => sheet(&mut grid, "HOW TO PLAY", texts::HELP, "any key to go on"),
            Some(Over::About) => {
                let place = &PLACES[self.place];
                sheet(
                    &mut grid,
                    &place.name.to_uppercase(),
                    place.about,
                    "any key to go on",
                );
            }
            Some(Over::Leave) => sheet(
                &mut grid,
                "LEAVE THE RING?",
                &["The night isn't over, and it will not be kept."],
                "q  leave        any other key  stay",
            ),
            None => {}
        }
        grid
    }

    fn sound_key(&self) -> &'static str {
        if self.muted { "m sound" } else { "m mute" }
    }

    fn title(&self, grid: &mut Grid, base: i32) {
        const SIGNS: [&str; 5] = [
            "█████ █   █  ███        █   █ ████ ",
            "  █   █   █ █   █       █   █ █   █",
            "  █   █ █ █ █   █  ███  █   █ ████ ",
            "  █   ██ ██ █   █       █   █ █    ",
            "  █   █   █  ███         ███  █    ",
        ];
        let mid = grid.cols as i32 / 2;
        for (i, line) in SIGNS.iter().enumerate() {
            for (k, glyph) in line.chars().enumerate() {
                if glyph != ' ' {
                    grid.text(mid - 17 + k as i32, 2 + i as i32, "█", GOLD, None, true);
                }
            }
        }
        center(
            grid,
            0,
            "Two pennies, one ring, and a pocket full of matches",
            DIM,
            false,
        );
        let place = &PLACES[self.place];
        let best =
            self.best[self.place].map_or(String::new(), |best| format!("   best night: {best}"));
        center(grid, base, &format!("◀  {}  ▶", place.name), GOLD, true);
        center(grid, base + 1, &format!("{}{best}", place.when), DIM, false);
        center(grid, base + 2, place.line, INK, false);
        center(grid, base + 3, texts::NEWS, DIM, false);
        let keys = format!(
            "←→ place   Space play   ? how to play   i about   {}   q quit",
            self.sound_key()
        );
        center(grid, base + 5, &keys, DIM, false);
    }

    fn end(&self, grid: &mut Grid, base: i32) {
        let result = self.night.result();
        grid.text(2, 0, PLACES[self.place].name, GOLD, None, true);
        sign(grid, 4, "THE RING IS CLOSED");
        let loans = match self.night.loans {
            0 => String::new(),
            n => format!(", {} paid back to the boxer", n * LOAN),
        };
        center(
            grid,
            base,
            &format!("You came with 20 matches and leave with {result}{loans}."),
            GOLD,
            true,
        );
        center(grid, base + 1, texts::rank(result), INK, false);
        let run = match self.night.best_run {
            0 => "You threw no heads tonight.".into(),
            1 => "Your best turn: one heads.".into(),
            n => format!("Your best turn: {n} heads in a row."),
        };
        let best = match (self.record, self.best[self.place]) {
            (true, _) => "  Your best night here!".into(),
            (_, Some(best)) => format!("  Best night here: {best}."),
            _ => String::new(),
        };
        center(grid, base + 2, &format!("{run}{best}"), DIM, false);
        center(
            grid,
            base + 5,
            "Space play again   q other places",
            DIM,
            false,
        );
    }

    fn table(&self, grid: &mut Grid, base: i32) {
        let night = &self.night;
        let cols = grid.cols as i32;
        // Above: where we are, what you have, how the pennies have fallen.
        grid.text(2, 0, PLACES[self.place].name, GOLD, None, true);
        let mut purse = format!("matches {}", night.purse);
        if night.loans > 0 {
            purse += &format!(" (owing {})", night.loans * LOAN);
        }
        center(grid, 0, &purse, INK, true);
        let left = format!("throws left {:>2}", night.throws.clamp(0, THROWS));
        grid.text(cols - left.len() as i32 - 2, 0, &left, DIM, None, false);
        let past: String = night
            .past
            .iter()
            .rev()
            .take(12)
            .rev()
            .map(|pair| match pair {
                Some(Side::Heads) => " H",
                Some(Side::Tails) => " T",
                None => " ·",
            })
            .collect();
        if !past.is_empty() {
            grid.text(
                cols - past.chars().count() as i32 - 2,
                1,
                &format!("{past} "),
                INK,
                Some(DARK),
                false,
            );
        }
        if night.center > 0 && !matches!(self.phase, Phase::Told) {
            let whose = if night.yours() {
                "your center".into()
            } else {
                format!("{}'s center", self.name(night.spinner))
            };
            let run = "●".repeat(night.run as usize)
                + &"○".repeat(RUN.saturating_sub(night.run) as usize);
            grid.text(
                1,
                1,
                &format!(" {whose} {}  heads {run} ", night.center),
                INK,
                Some(DARK),
                false,
            );
        }
        if let Some(bet) = night.bet {
            let side = if bet.side == Side::Heads {
                "heads"
            } else {
                "tails"
            };
            let text = format!(
                " your bet: {} on {side}, against {} ",
                bet.amount,
                self.name(bet.with)
            );
            grid.text(1, 2, &text, GOLD, Some(DARK), false);
        }

        let mut keys = String::from("Space go on");
        match self.phase {
            Phase::Offer => {
                self.said(grid, base, "\"The kip comes to you. Will you spin?\"");
                choices(
                    grid,
                    base + 3,
                    &["Take the kip", "Let it go by"],
                    self.choice,
                );
                keys = "←→ choose   Space go".into();
            }
            Phase::Stake => {
                said_plain(
                    grid,
                    base,
                    "\"Set the center, spinner!\"",
                    "Heads doubles it, tails loses it. No taking it out before three heads.",
                );
                let line = format!("◀ {} ▶  in the center", self.amount);
                center(grid, base + 3, &line, GOLD, true);
                keys = format!("←→ how many (1 to {})   Space set it", self.most());
            }
            Phase::Bet => {
                let who = format!(
                    "\"{} has the kip! Place your bets!\"",
                    self.name(night.spinner)
                );
                self.said(grid, base, &who);
                let bets = [
                    format!("{} on heads", self.amount),
                    format!("{} on tails", self.amount),
                    "Just watch".into(),
                ];
                choices(
                    grid,
                    base + 3,
                    &bets.each_ref().map(String::as_str),
                    self.choice,
                );
                keys = "←→ side   ↑↓ how many   Space come in, spinner!".into();
            }
            Phase::Aim => {
                said_plain(grid, base, &self.call, &self.note);
                self.meter(grid, base + 3);
                keys = "Space throw, with the marker in the bright part".into();
            }
            Phase::Flight { barred, .. } => {
                let call = if barred && self.since > 0.8 {
                    &self.call
                } else {
                    "\"Come in, spinner!\""
                };
                if self.since > 0.35 {
                    sign(
                        grid,
                        4,
                        if barred && self.since > 0.8 {
                            "BARRED"
                        } else {
                            "UP THEY GO!"
                        },
                    );
                }
                said_plain(grid, base, call, texts::CHATTER[self.chat]);
                keys = "Space skip".into();
            }
            Phase::Landing { throw } => {
                let first = self.since > 1.6;
                let name = |side| {
                    if side == Side::Heads {
                        "Heads"
                    } else {
                        "Tails"
                    }
                };
                let call = if first {
                    format!("\"{} ... and ...\"", name(throw.0))
                } else {
                    "\"Wait for it ...\"".into()
                };
                said_plain(grid, base, &call, "");
                keys = "Space skip".into();
            }
            Phase::Told => {
                center(grid, base, &self.call, INK, true);
                center(grid, base + 2, &self.note, GOLD, false);
            }
            Phase::Take => {
                let line = format!(
                    "{} matches in the center. Take them, or double them?",
                    night.center
                );
                said_plain(grid, base, "\"Your say, spinner!\"", &line);
                choices(
                    grid,
                    base + 3,
                    &["Toss the kip and take them", "Keep spinning"],
                    self.choice,
                );
                keys = "←→ choose   Space go".into();
            }
            _ => {}
        }
        center(
            grid,
            base + 5,
            &format!("{keys}   ? help   {}   q leave", self.sound_key()),
            DIM,
            false,
        );
    }

    /// The ringkeeper's line, with news or some chatter below it.
    fn said(&self, grid: &mut Grid, base: i32, line: &str) {
        let first = self.night.throws == THROWS || self.call.contains("Cleaned");
        said_plain(
            grid,
            base,
            line,
            if first {
                &self.note
            } else {
                texts::CHATTER[self.chat]
            },
        );
    }

    fn meter(&self, grid: &mut Grid, row: i32) {
        let wide = 41;
        let from = grid.cols as i32 / 2 - wide / 2;
        let at = (self.marker() * (wide - 1) as f32).round() as i32;
        for i in 0..wide {
            let part = i as f32 / (wide - 1) as f32;
            let good = (GOOD[0]..=GOOD[1]).contains(&part);
            let (glyph, color) = if good {
                ("━", GOLD)
            } else {
                ("─", [110, 96, 84])
            };
            grid.text(from + i, row, glyph, color, None, good);
        }
        grid.text(from + at, row, "█", [255, 255, 255], None, true);
        grid.text(from - 5, row, "low", DIM, None, false);
        grid.text(from + wide + 2, row, "wild", DIM, None, false);
    }
}

fn center(grid: &mut Grid, row: i32, text: &str, fg: [u8; 3], bold: bool) {
    let col = (grid.cols as i32 - text.chars().count() as i32) / 2;
    grid.text(col, row, text, fg, None, bold);
}

fn said_plain(grid: &mut Grid, base: i32, call: &str, note: &str) {
    center(grid, base, call, INK, true);
    center(grid, base + 1, note, DIM, false);
}

/// A sign over the picture.
fn sign(grid: &mut Grid, row: i32, text: &str) {
    let text = format!("  {text}  ");
    let col = (grid.cols as i32 - text.chars().count() as i32) / 2;
    grid.text(col, row, &text, DARK, Some(SIGN), false);
}

fn choices(grid: &mut Grid, row: i32, all: &[&str], chosen: usize) {
    let wide: usize = all.iter().map(|text| text.chars().count() + 7).sum();
    let mut col = (grid.cols as i32 - wide as i32) / 2;
    for (i, text) in all.iter().enumerate() {
        if i == chosen {
            grid.text(col, row, &format!(" ▸ {text}  "), DARK, Some(SIGN), false);
        } else {
            grid.text(col, row, &format!("   {text}  "), INK, None, false);
        }
        col += text.chars().count() as i32 + 7;
    }
}

fn sheet(grid: &mut Grid, title: &str, lines: &[&str], keys: &str) {
    let wide = lines
        .iter()
        .map(|line| line.chars().count())
        .max()
        .unwrap_or(0)
        .max(36)
        + 6;
    let high = lines.len() as i32 + 4;
    let col = (grid.cols as i32 - wide as i32) / 2;
    let top = ((grid.rows as i32 - high) / 2).max(0);
    for row in 0..high {
        grid.text(col, top + row, &" ".repeat(wide), INK, Some(SHEET), false);
    }
    center(grid, top + 1, title, GOLD, true);
    for (i, line) in lines.iter().enumerate() {
        grid.text(col + 3, top + 2 + i as i32, line, INK, None, false);
    }
    center(grid, top + high - 1, keys, DIM, false);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Plays whole nights by pressing keys, drawing now and then.
    #[test]
    fn whole_nights_play_through() {
        for seed in 0..12 {
            let mut app = App::new(seed, [None; 4], true);
            app.start(seed as usize % 4);
            let mut rng = crate::game::Rng::new(seed + 99);
            let mut ticks = 0;
            while app.phase != Phase::End {
                app.tick(0.1);
                ticks += 1;
                assert!(ticks < 40_000, "stuck in {:?}", app.phase);
                assert!(app.night.purse >= 0);
                if rng.chance(0.3) {
                    let keys = [
                        KeyCode::Char(' '),
                        KeyCode::Char(' '),
                        KeyCode::Right,
                        KeyCode::Up,
                        KeyCode::PageUp,
                    ];
                    app.key(keys[rng.below(keys.len())]);
                }
                if ticks % 97 == 0 {
                    app.draw(80, 24, Colours::True);
                }
            }
            assert!(app.changed && app.best[seed as usize % 4].is_some());
        }
    }

    #[test]
    fn every_text_fits_eighty_columns() {
        let widest = |lines: &[&str]| lines.iter().map(|l| l.chars().count()).max().unwrap();
        assert!(widest(texts::HELP) <= 72 && texts::HELP.len() <= 20);
        for place in &PLACES {
            assert!(widest(place.about) <= 72 && place.line.len() <= 76);
        }
        assert!(widest(&texts::CHATTER) <= 76);
    }

    #[test]
    fn small_windows_do_no_harm() {
        let app = App::new(1, [None; 4], true);
        for size in [(1, 1), (10, 3), (59, 40), (60, 20), (300, 90)] {
            app.draw(size.0, size.1, Colours::True);
        }
    }
}
