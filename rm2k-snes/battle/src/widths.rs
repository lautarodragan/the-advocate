//! The database's numbers the console keeps narrower than RM2k, cut to
//! what fits, each cut said in a line for `degradations.json`.
//!
//! RM2k keeps them all in 32-bit ints. The console keeps an enemy's HP in a
//! word, as every combatant's —`BA_HP` in the runtime's far RAM—, and an
//! item's price in a word; a troop's experience and gold add up in 24 bits
//! —`troop_exp` and `troop_gold`, with their high bytes—, so an enemy gives
//! at most an eighth of that, and eight of them still fit. Past that, the
//! assembler refused the table with a range error and no name: Zounds'
//! debug enemy has 99,999 HP and gives 9,999,999 experience, and Alter
//! Aila's two last bosses have 99,999 HP.
//!
//! **Cut, not refused**, as a long flash is shortened: the game is still the
//! game, and the line says which one lost what. In an RPG Maker 2000 game
//! an enemy at the experience cut, 2,097,151, still takes anyone to
//! `MaxExpValue`'s 999,999, and the gold to the party's 999,999: only the
//! victory's line says a smaller number. In a 2003 one, whose cap is
//! 9,999,999, an actor that far from it gains less.
//!
//! Everyone who reads the database calls these —the battle's [`crate::db`],
//! and the converter, which notes the lines—, so the model and the ROM see
//! the same numbers.

use crate::db::ENEMIES_MAX;
use ditto::schema::{Enemy, Item};

/// The most HP an enemy has, and an item's price: a word.
pub const WORD_MAX: i32 = 0xFFFF;
/// The most experience or gold an enemy gives: eight of them add up in the
/// 24 bits of a troop's.
pub const ENEMY_REWARD_MAX: i32 = 0xFF_FFFF / ENEMIES_MAX as i32;

/// Cuts `enemy`'s numbers to what the console keeps; the line that says
/// what it lost, if it lost something.
pub fn fit_enemy(enemy: &mut Enemy) -> Option<String> {
    let mut cut = Vec::new();
    for (what, value, max) in [
        ("HP", &mut enemy.max_hp, WORD_MAX),
        ("experience", &mut enemy.exp, ENEMY_REWARD_MAX),
        ("gold", &mut enemy.gold, ENEMY_REWARD_MAX),
    ] {
        if *value > max {
            cut.push(format!("{what} {value} to {max}"));
            *value = max;
        }
    }
    (!cut.is_empty()).then(|| {
        format!(
            "enemy {} \"{}\" cut to what the console keeps: {}",
            enemy.id,
            enemy.name,
            cut.join(", ")
        )
    })
}

/// The same for `item`'s price, which the shop and the inventory keep in a
/// word.
pub fn fit_item(item: &mut Item) -> Option<String> {
    (item.price > WORD_MAX).then(|| {
        let line = format!(
            "item {} \"{}\" costs {}, cut to {WORD_MAX}: the console keeps a price in a word",
            item.id, item.name, item.price
        );
        item.price = WORD_MAX;
        line
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Zounds' debug enemy: 99,999 HP, 9,999,999 experience and 999,999
    /// gold. The HP to a word and the experience to an eighth of 24 bits,
    /// the gold as it is; one line names it and says all of it.
    #[test]
    fn an_enemy_past_the_widths_is_cut_and_said() {
        let mut tester = Enemy {
            id: 1,
            name: "TESTER".into(),
            max_hp: 99_999,
            exp: 9_999_999,
            gold: 999_999,
            ..Enemy::default()
        };
        let line = fit_enemy(&mut tester).expect("a cut");
        assert_eq!(
            (tester.max_hp, tester.exp, tester.gold),
            (0xFFFF, 2_097_151, 999_999)
        );
        assert_eq!(
            line,
            "enemy 1 \"TESTER\" cut to what the console keeps: \
             HP 99999 to 65535, experience 9999999 to 2097151"
        );
        assert!(
            fit_enemy(&mut tester).is_none(),
            "and nothing the second time"
        );
        let mut item = Item {
            id: 4,
            name: "Crown".into(),
            price: 500_000,
            ..Item::default()
        };
        assert!(fit_item(&mut item).is_some());
        assert_eq!(item.price, 0xFFFF);
    }
}
