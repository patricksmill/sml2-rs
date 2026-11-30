//! Achievement conditions for *Super Mario Land 2*, reported to
//! [Recomp Achievements](https://github.com/elripalda/RecompAchievements).
//!
//! The port is an events source: when a condition here is met, the host fires
//! [`Achievement::event`] over RecompLauncher's channel and the hosted list
//! maps that name to an achievement. Titles, descriptions and points live in
//! that list (draft: `docs/recomp-achievements.json`), not in the game, so they
//! can change without a release. RecompLauncher owns the toast, the saved
//! unlocks and the profile; this crate keeps nothing between launches.
//!
//! Criteria are evaluated from typed gameplay events rather than an emulated
//! memory bus. Level ids are the ROM's `sCurLevel` (the zero-based index
//! documented in `docs/route-matrix.md`); boss ids are the definition indices
//! from [`sml2_core::scene::boss_def_index`](crate::scene::boss_def_index).
//! Secret levels are the six course ids reached from the zones' alternate
//! exits, verified against the extracted map clusters.

use std::collections::BTreeSet;

/// `MarioPowerup::Small as u8`: the only form that satisfies a "Small Mario"
/// criterion.
pub const POWERUP_SMALL: u8 = 0;

/// Enemies defeated for [`Achievement::Defeat99Enemies`].
pub const ENEMIES_REQUIRED: u32 = 99;
/// Lives held (without a 99-up) for [`Achievement::Reach20Lives`].
pub const LIVES_REQUIRED: u8 = 20;
/// Coin counter value for [`Achievement::Carry999Coins`].
pub const COINS_REQUIRED: u16 = 999;
/// Exits cleared for [`Achievement::AllExits`].
pub const EXITS_REQUIRED: u8 = 31;
/// Number of secret courses for [`Achievement::AllSecretCourses`].
pub const SECRET_LEVEL_COUNT: usize = 6;

/// Zero-based ROM level ids (`sCurLevel`) used by the criteria. The names are
/// the extracted route-matrix labels, in zone order.
pub mod level_id {
    /// The tutorial stage (`Level1` / Mushroom House).
    pub const MUSHROOM_HOUSE: u8 = 0;
    pub const TREE_ZONE_1: u8 = 1;
    pub const TREE_ZONE_2: u8 = 2;
    pub const TREE_ZONE_3: u8 = 3;
    pub const TREE_ZONE_4: u8 = 4;
    /// Owl Course, the Tree Zone boss arena (def 0).
    pub const TREE_ZONE_5: u8 = 5;
    pub const PUMPKIN_ZONE_1: u8 = 6;
    pub const PUMPKIN_ZONE_2: u8 = 7;
    pub const PUMPKIN_ZONE_3: u8 = 8;
    /// Witch's Mansion, the Pumpkin Zone boss arena (def 1).
    pub const PUMPKIN_ZONE_4: u8 = 9;
    pub const MARIO_ZONE_1: u8 = 10;
    pub const MARIO_ZONE_2: u8 = 11;
    pub const MARIO_ZONE_3: u8 = 12;
    /// Block Course, the Mario Zone boss arena (def 2).
    pub const MARIO_ZONE_4: u8 = 13;
    pub const TURTLE_ZONE_1: u8 = 14;
    pub const TURTLE_ZONE_2: u8 = 15;
    /// Whale Course, the Turtle Zone boss arena (def 3).
    pub const TURTLE_ZONE_3: u8 = 16;
    /// A Turtle-tileset secret-course variant (`Secret Course 02`), not one of
    /// the six counted secret courses.
    pub const TURTLE_SECRET_VARIANT: u8 = 17;
    /// Moon Course, Space Zone 1.
    pub const SPACE_ZONE_1: u8 = 18;
    /// Star Course, Space Zone 2 and the Tatanga arena (def 4).
    pub const SPACE_ZONE_2: u8 = 19;
    pub const MACRO_ZONE_1: u8 = 20;
    pub const MACRO_ZONE_2: u8 = 21;
    pub const MACRO_ZONE_3: u8 = 22;
    /// Attic Course, the Macro Zone boss arena (def 5).
    pub const MACRO_ZONE_4: u8 = 23;
    /// Captured Mario's Castle; Wario's arena (def 6).
    pub const WARIO_CASTLE: u8 = 24;
    /// An autoscrolling tutorial-tileset variant (`Secret Course 01`), not one
    /// of the six counted secret courses.
    pub const TUTORIAL_SECRET_VARIANT: u8 = 25;
    /// Secret Course 6 (Turtle Zone).
    pub const SECRET_TURTLE: u8 = 26;
    /// Secret Course 4 (Pumpkin Zone).
    pub const SECRET_PUMPKIN_4: u8 = 27;
    /// Secret Course 2 (Space Zone).
    pub const SECRET_SPACE: u8 = 28;
    /// Secret Course 1 (Tree Zone).
    pub const SECRET_TREE: u8 = 29;
    /// Secret Course 3 (Macro Zone).
    pub const SECRET_MACRO: u8 = 30;
    /// Secret Course 5 (Pumpkin Zone).
    pub const SECRET_PUMPKIN_5: u8 = 31;
}

/// Boss definition ids, exactly as
/// [`crate::scene::boss_def_index`] assigns them from the boss level's
/// `sCurLevel`.
pub mod boss_id {
    /// Tree Zone: Big Bird.
    pub const BIG_BIRD: u8 = 0;
    /// Pumpkin Zone: the Witch.
    pub const WITCH: u8 = 1;
    /// Mario Zone: the Three Little Pigs.
    pub const THREE_PIGS: u8 = 2;
    /// Turtle Zone: the Octopus.
    pub const OCTOPUS: u8 = 3;
    /// Space Zone: Tatanga.
    pub const TATANGA: u8 = 4;
    /// Macro Zone: the Sewer Rat.
    pub const SEWER_RAT: u8 = 5;
    /// Wario's Castle: Wario (first form; phase exits stay in this id family).
    pub const WARIO: u8 = 6;
}

/// The six secret courses counted by [`Achievement::AllSecretCourses`]: Tree 1, Space 2,
/// Macro 3, Pumpkin 4 and 5, Turtle 6.
pub const SECRET_LEVEL_IDS: [u8; SECRET_LEVEL_COUNT] = [
    level_id::SECRET_TREE,
    level_id::SECRET_SPACE,
    level_id::SECRET_MACRO,
    level_id::SECRET_PUMPKIN_4,
    level_id::SECRET_PUMPKIN_5,
    level_id::SECRET_TURTLE,
];

/// Whether `level_id` is one of the six secret courses.
pub const fn is_secret_level(level: u8) -> bool {
    matches!(
        level,
        level_id::SECRET_TREE
            | level_id::SECRET_SPACE
            | level_id::SECRET_MACRO
            | level_id::SECRET_PUMPKIN_4
            | level_id::SECRET_PUMPKIN_5
            | level_id::SECRET_TURTLE
    )
}

/// One achievement condition. Declaration order is the draft list's id order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Achievement {
    /// Tree Zone's golden coin was awarded.
    TreeZoneCoin,
    /// Space Zone's golden coin was awarded.
    SpaceZoneCoin,
    /// Macro Zone's golden coin was awarded.
    MacroZoneCoin,
    /// Pumpkin Zone's golden coin was awarded.
    PumpkinZoneCoin,
    /// Mario Zone's golden coin was awarded.
    MarioZoneCoin,
    /// Turtle Zone's golden coin was awarded.
    TurtleZoneCoin,
    /// All six golden coins are held.
    AllGoldenCoins,
    /// Wario was defeated.
    BeatWario,
    /// [`ENEMIES_REQUIRED`] enemies defeated in one run.
    Defeat99Enemies,
    /// [`LIVES_REQUIRED`] lives held without a 99-up this run.
    Reach20Lives,
    /// The coin counter reached [`COINS_REQUIRED`].
    Carry999Coins,
    /// All six secret courses cleared in one run.
    AllSecretCourses,
    /// The exit tally reached [`EXITS_REQUIRED`].
    AllExits,
    /// Tree Zone 3 cleared as Small Mario with over 340 seconds left.
    TreeZone3SmallTimed,
    /// Tree Zone's boss course cleared as Small Mario without a checkpoint.
    TreeBossSmallNoCheckpoint,
    /// Space Zone 1 cleared as Small Mario with over 625 seconds left.
    SpaceZone1SmallTimed,
    /// Space Zone's boss course cleared as Small Mario without a checkpoint.
    SpaceBossSmallNoCheckpoint,
    /// Macro Zone 3 cleared as Small Mario with over 330 seconds left.
    MacroZone3SmallTimed,
    /// Macro Zone's boss course cleared as Small Mario without a checkpoint.
    MacroBossSmallNoCheckpoint,
    /// Pumpkin Zone 1 cleared as Small Mario with over 445 seconds left.
    PumpkinZone1SmallTimed,
    /// Pumpkin Zone 2 cleared as Small Mario with over 320 seconds left.
    PumpkinZone2SmallTimed,
    /// Pumpkin Zone's boss course cleared as Small Mario without a checkpoint.
    PumpkinBossSmallNoCheckpoint,
    /// Mario Zone 1 cleared as Small Mario with over 340 seconds left.
    MarioZone1SmallTimed,
    /// Mario Zone's boss course cleared as Small Mario without a checkpoint.
    MarioBossSmallNoCheckpoint,
    /// Turtle Zone's boss course cleared as Small Mario without a checkpoint.
    TurtleBossSmallNoCheckpoint,
    /// Turtle Zone 2 cleared as Small Mario with over 530 seconds left.
    TurtleZone2SmallTimed,
    /// Wario beaten as Small Mario with over 650 seconds left.
    CastleSmallTimed,
    /// The Game Over screen played Totaka's Song.
    HearTotakaSong,
}

impl Achievement {
    /// The Recomp Achievements event name the hosted list maps to this
    /// achievement. Stable: renaming one orphans it in the list.
    pub const fn event(self) -> &'static str {
        match self {
            Achievement::TreeZoneCoin => "clear_tree_zone",
            Achievement::SpaceZoneCoin => "clear_space_zone",
            Achievement::MacroZoneCoin => "clear_macro_zone",
            Achievement::PumpkinZoneCoin => "clear_pumpkin_zone",
            Achievement::MarioZoneCoin => "clear_mario_zone",
            Achievement::TurtleZoneCoin => "clear_turtle_zone",
            Achievement::AllGoldenCoins => "all_golden_coins",
            Achievement::BeatWario => "beat_wario",
            Achievement::Defeat99Enemies => "defeat_99_enemies",
            Achievement::Reach20Lives => "reach_20_lives",
            Achievement::Carry999Coins => "carry_999_coins",
            Achievement::AllSecretCourses => "clear_all_secret_courses",
            Achievement::AllExits => "clear_all_exits",
            Achievement::TreeZone3SmallTimed => "tree_zone_3_small_timed",
            Achievement::TreeBossSmallNoCheckpoint => "tree_boss_small_no_checkpoint",
            Achievement::SpaceZone1SmallTimed => "space_zone_1_small_timed",
            Achievement::SpaceBossSmallNoCheckpoint => "space_boss_small_no_checkpoint",
            Achievement::MacroZone3SmallTimed => "macro_zone_3_small_timed",
            Achievement::MacroBossSmallNoCheckpoint => "macro_boss_small_no_checkpoint",
            Achievement::PumpkinZone1SmallTimed => "pumpkin_zone_1_small_timed",
            Achievement::PumpkinZone2SmallTimed => "pumpkin_zone_2_small_timed",
            Achievement::PumpkinBossSmallNoCheckpoint => "pumpkin_boss_small_no_checkpoint",
            Achievement::MarioZone1SmallTimed => "mario_zone_1_small_timed",
            Achievement::MarioBossSmallNoCheckpoint => "mario_boss_small_no_checkpoint",
            Achievement::TurtleBossSmallNoCheckpoint => "turtle_boss_small_no_checkpoint",
            Achievement::TurtleZone2SmallTimed => "turtle_zone_2_small_timed",
            Achievement::CastleSmallTimed => "castle_small_timed",
            Achievement::HearTotakaSong => "hear_totaka_song",
        }
    }

    /// All achievements, in declaration order.
    pub const fn all() -> &'static [Achievement] {
        ALL_ACHIEVEMENTS
    }
}

/// All achievements, in declaration order. The `events_are_unique_and_listed`
/// test keeps this in step with the enum and the draft list.
pub const ALL_ACHIEVEMENTS: &[Achievement] = &[
    Achievement::TreeZoneCoin,
    Achievement::SpaceZoneCoin,
    Achievement::MacroZoneCoin,
    Achievement::PumpkinZoneCoin,
    Achievement::MarioZoneCoin,
    Achievement::TurtleZoneCoin,
    Achievement::AllGoldenCoins,
    Achievement::BeatWario,
    Achievement::Defeat99Enemies,
    Achievement::Reach20Lives,
    Achievement::Carry999Coins,
    Achievement::AllSecretCourses,
    Achievement::AllExits,
    Achievement::TreeZone3SmallTimed,
    Achievement::TreeBossSmallNoCheckpoint,
    Achievement::SpaceZone1SmallTimed,
    Achievement::SpaceBossSmallNoCheckpoint,
    Achievement::MacroZone3SmallTimed,
    Achievement::MacroBossSmallNoCheckpoint,
    Achievement::PumpkinZone1SmallTimed,
    Achievement::PumpkinZone2SmallTimed,
    Achievement::PumpkinBossSmallNoCheckpoint,
    Achievement::MarioZone1SmallTimed,
    Achievement::MarioBossSmallNoCheckpoint,
    Achievement::TurtleBossSmallNoCheckpoint,
    Achievement::TurtleZone2SmallTimed,
    Achievement::CastleSmallTimed,
    Achievement::HearTotakaSong,
];

/// A typed gameplay fact the tracker observes. Runtime emits these from native
/// state; it never inspects the tracker's internals.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameEvent {
    /// A level was cleared. `level_id` is ROM `sCurLevel`; `powerup` is the raw
    /// `sCurPowerup`; `seconds_left` is the decimal in-level timer.
    LevelClear {
        level_id: u8,
        powerup: u8,
        seconds_left: u16,
        checkpoint_used: bool,
        secret_exit: bool,
    },
    /// A boss reached its defeat/reward state. `boss_id` is the
    /// `boss_def_index` value.
    BossDefeat {
        boss_id: u8,
        powerup: u8,
        checkpoint_used: bool,
        seconds_left: u16,
    },
    /// A zone's golden coin was awarded. `coin_index` follows the ROM's
    /// `GOLDEN_COINS` order: Tree, Pumpkin, Mario, Turtle, Space, Macro.
    GoldenCoinAwarded { coin_index: u8 },
    /// All six golden coins are held.
    AllGoldenCoinsHeld,
    /// Wario was defeated (the ending/reward path ran).
    WarioDefeated,
    /// The level-clear tally changed. `tally` is the **decimal** exit count;
    /// runtime decodes the ROM's BCD byte at the event boundary (`0x31` -> 31).
    ExitCountUpdated { tally: u8 },
    /// The coin counter reached `total_coins` (decimal, 0..=999, not lifetime).
    CoinsUpdated { total_coins: u16 },
    /// A life total changed. `new_lives` is decimal; `is_99up` marks a 99-up
    /// jump, which invalidates [`Achievement::Reach20Lives`].
    LivesEarned { new_lives: u8, is_99up: bool },
    /// A regular enemy was defeated. Boss parts are not counted.
    EnemyDefeated,
    /// The Game Over screen played Totaka's Song.
    TotakaSongPlayed,
}

/// Incremental achievement observer.
///
/// `observe` returns only achievements unlocked by that call, in a stable
/// order, and never returns one twice. `restore_unlocked` carries unlocks
/// into a fresh tracker without re-emitting them.
#[derive(Debug, Clone, Default)]
pub struct AchievementTracker {
    unlocked: BTreeSet<Achievement>,
    enemies_defeated: u32,
    lives_peak: u8,
    /// [`Achievement::Reach20Lives`] is a per-run criterion. A 99-up inflates the counter, so
    /// no later ordinary `LivesEarned` event in this tracker's lifetime may
    /// satisfy it; a new run must start from a fresh tracker.
    heart_disqualified: bool,
    secret_levels_cleared: BTreeSet<u8>,
}

impl AchievementTracker {
    pub fn new() -> Self {
        Self::default()
    }

    /// Achievements unlocked so far, in id order.
    pub fn unlocked(&self) -> &BTreeSet<Achievement> {
        &self.unlocked
    }

    pub fn is_unlocked(&self, id: Achievement) -> bool {
        self.unlocked.contains(&id)
    }

    /// Mark achievements as already unlocked so they are not reported again.
    pub fn restore_unlocked<I: IntoIterator<Item = Achievement>>(&mut self, ids: I) {
        self.unlocked.extend(ids);
    }

    /// Evaluate `event`, returning the achievements this call newly unlocked.
    pub fn observe(&mut self, event: &GameEvent) -> Vec<Achievement> {
        let mut newly = Vec::new();
        match *event {
            GameEvent::LevelClear {
                level_id: level,
                powerup,
                seconds_left,
                secret_exit: _,
                checkpoint_used: _,
            } => {
                if powerup == POWERUP_SMALL {
                    if let Some(id) = speed_run_achievement(level, seconds_left) {
                        self.grant(id, &mut newly);
                    }
                    // Wario's Castle has no goal bell, but some runtimes report
                    // the castle as a level clear; accept either path.
                    if level == level_id::WARIO_CASTLE && seconds_left > 650 {
                        self.grant(Achievement::CastleSmallTimed, &mut newly);
                    }
                }
                if is_secret_level(level) {
                    self.secret_levels_cleared.insert(level);
                    if self.secret_levels_cleared.len() >= SECRET_LEVEL_COUNT {
                        self.grant(Achievement::AllSecretCourses, &mut newly);
                    }
                }
            }
            GameEvent::BossDefeat {
                boss_id: boss,
                powerup,
                checkpoint_used,
                seconds_left,
            } => {
                let small = powerup == POWERUP_SMALL;
                let checkpointless = !checkpoint_used;
                let id = match boss {
                    boss_id::BIG_BIRD => Some(Achievement::TreeBossSmallNoCheckpoint),
                    boss_id::WITCH => Some(Achievement::PumpkinBossSmallNoCheckpoint),
                    boss_id::THREE_PIGS => Some(Achievement::MarioBossSmallNoCheckpoint),
                    boss_id::OCTOPUS => Some(Achievement::TurtleBossSmallNoCheckpoint),
                    boss_id::TATANGA => Some(Achievement::SpaceBossSmallNoCheckpoint),
                    boss_id::SEWER_RAT => Some(Achievement::MacroBossSmallNoCheckpoint),
                    _ => None,
                };
                if small && checkpointless {
                    if let Some(id) = id {
                        self.grant(id, &mut newly);
                    }
                }
                if boss == boss_id::WARIO {
                    self.grant(Achievement::BeatWario, &mut newly);
                    if small && seconds_left > 650 {
                        self.grant(Achievement::CastleSmallTimed, &mut newly);
                    }
                }
            }
            GameEvent::GoldenCoinAwarded { coin_index } => {
                if let Some(id) = zone_achievement(coin_index) {
                    self.grant(id, &mut newly);
                }
            }
            GameEvent::AllGoldenCoinsHeld => {
                self.grant(Achievement::AllGoldenCoins, &mut newly);
            }
            GameEvent::WarioDefeated => {
                self.grant(Achievement::BeatWario, &mut newly);
            }
            GameEvent::ExitCountUpdated { tally } => {
                if tally >= EXITS_REQUIRED {
                    self.grant(Achievement::AllExits, &mut newly);
                }
            }
            GameEvent::CoinsUpdated { total_coins } => {
                if total_coins >= COINS_REQUIRED {
                    self.grant(Achievement::Carry999Coins, &mut newly);
                }
            }
            GameEvent::LivesEarned { new_lives, is_99up } => {
                if is_99up {
                    self.heart_disqualified = true;
                } else if !self.heart_disqualified {
                    self.lives_peak = self.lives_peak.max(new_lives);
                    if self.lives_peak >= LIVES_REQUIRED {
                        self.grant(Achievement::Reach20Lives, &mut newly);
                    }
                }
            }
            GameEvent::EnemyDefeated => {
                self.enemies_defeated = self.enemies_defeated.saturating_add(1);
                if self.enemies_defeated >= ENEMIES_REQUIRED {
                    self.grant(Achievement::Defeat99Enemies, &mut newly);
                }
            }
            GameEvent::TotakaSongPlayed => {
                self.grant(Achievement::HearTotakaSong, &mut newly);
            }
        }
        newly
    }

    fn grant(&mut self, id: Achievement, newly: &mut Vec<Achievement>) {
        if self.unlocked.insert(id) {
            newly.push(id);
        }
    }
}

/// The timer achievement for a regular level, if `seconds_left` clears its
/// "over N" threshold. Levels without a speed-run achievement return `None`.
fn speed_run_achievement(level: u8, seconds_left: u16) -> Option<Achievement> {
    match level {
        level_id::PUMPKIN_ZONE_1 if seconds_left > 445 => Some(Achievement::PumpkinZone1SmallTimed),
        level_id::PUMPKIN_ZONE_2 if seconds_left > 320 => Some(Achievement::PumpkinZone2SmallTimed),
        level_id::TREE_ZONE_3 if seconds_left > 340 => Some(Achievement::TreeZone3SmallTimed),
        level_id::SPACE_ZONE_1 if seconds_left > 625 => Some(Achievement::SpaceZone1SmallTimed),
        level_id::MACRO_ZONE_3 if seconds_left > 330 => Some(Achievement::MacroZone3SmallTimed),
        level_id::MARIO_ZONE_1 if seconds_left > 340 => Some(Achievement::MarioZone1SmallTimed),
        level_id::TURTLE_ZONE_2 if seconds_left > 530 => Some(Achievement::TurtleZone2SmallTimed),
        _ => None,
    }
}

/// The zone-completion achievement for a golden-coin index, in ROM order.
fn zone_achievement(coin_index: u8) -> Option<Achievement> {
    match coin_index {
        0 => Some(Achievement::TreeZoneCoin),
        1 => Some(Achievement::PumpkinZoneCoin),
        2 => Some(Achievement::MarioZoneCoin),
        3 => Some(Achievement::TurtleZoneCoin),
        4 => Some(Achievement::SpaceZoneCoin),
        5 => Some(Achievement::MacroZoneCoin),
        _ => None,
    }
}

#[cfg(test)]
#[path = "achievements/tests.rs"]
mod tests;
