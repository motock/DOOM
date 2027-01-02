//! Maps made by chance, to try the map maker with: squares whose corners
//! were pushed about, some of them missing and some with a pillar, so that
//! hardly a line is straight up or across.

use std::fmt::Write;

/// Numbers that look random and are the same each time (xorshift).
pub struct Numbers(u64);

impl Numbers {
    pub fn new(seed: u64) -> Numbers {
        Numbers((seed + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15))
    }

    pub fn below(&mut self, limit: i32) -> i32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 16) % limit as u64) as i32
    }
}

/// How many squares there are in a row, and how long their sides are.
pub const SQUARES: i32 = 6;
pub const SIZE: i32 = 160;

/// The text of a map. The square at the bottom left is always there, and
/// has all the starts.
pub fn random_map(seed: u64) -> String {
    let mut numbers = Numbers::new(seed);
    let mut corners = Vec::new();
    for y in 0..=SQUARES {
        for x in 0..=SQUARES {
            let mut push = || numbers.below(49) - 24;
            corners.push((x * SIZE + push(), y * SIZE + push()));
        }
    }
    let mut text = "map E1M1\n".to_string();
    for y in 0..SQUARES {
        for x in 0..SQUARES {
            let first = (x, y) == (0, 0);
            if !first && numbers.below(5) == 0 {
                continue;
            }
            let floor = 8 * numbers.below(4);
            let corner = |dx: i32, dy: i32| {
                let (x, y) = corners[((y + dy) * (SQUARES + 1) + x + dx) as usize];
                format!("{x},{y}")
            };
            writeln!(text, "sector s{x}-{y}").unwrap();
            writeln!(
                text,
                "floor {floor} FLOOR4_8\nceiling {} CEIL3_5",
                floor + 104
            )
            .unwrap();
            writeln!(text, "light {}\nwall STARTAN3", 128 + 8 * floor / 2).unwrap();
            let square = [corner(0, 0), corner(0, 1), corner(1, 1), corner(1, 0)];
            writeln!(text, "area {}", square.join(" ")).unwrap();
            if !first && numbers.below(3) == 0 {
                let (x, y) = (x * SIZE + SIZE / 2, y * SIZE + SIZE / 2);
                let (a, b) = (8 + numbers.below(17), numbers.below(17));
                writeln!(
                    text,
                    "hole {},{} {},{} {},{}",
                    x - a,
                    y - b,
                    x + b,
                    y + a,
                    x + a,
                    y - a
                )
                .unwrap();
            }
        }
    }
    for start in ["player1", "player2", "player3", "player4"] {
        writeln!(text, "thing {start} 80,80 45").unwrap();
    }
    text + &"thing deathmatch 80,80 45\n".repeat(4)
}
