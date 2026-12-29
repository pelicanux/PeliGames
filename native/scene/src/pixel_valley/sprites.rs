//! Small drawings, one character for each cell. A space has no color.

pub struct Sprite {
    pub rows: &'static [&'static str],
    pub colors: &'static [(char, u32)],
}

impl Sprite {
    pub fn width(&self) -> i32 {
        self.rows.iter().map(|row| row.len()).max().unwrap_or(0) as i32
    }

    pub fn height(&self) -> i32 {
        self.rows.len() as i32
    }

    /// Each cell with a color, from the upper left corner.
    pub fn cells(&self) -> impl Iterator<Item = (i32, i32, char, u32)> {
        self.rows.iter().enumerate().flat_map(move |(y, row)| {
            row.chars().enumerate().filter_map(move |(x, mark)| {
                let (_, color) = self.colors.iter().find(|(name, _)| *name == mark)?;
                Some((x as i32, y as i32, mark, *color))
            })
        })
    }
}

/// The glass of the windows, which has a light at night.
pub const GLASS: char = 'g';

pub const HOUSE: Sprite = Sprite {
    rows: &[
        "                              kkkk      ",
        "                              kcCk      ",
        "                              kcCk      ",
        "         kkkkkkkkkkkkkkkkkkkkkkcCk      ",
        "        krrrrrrrrrrrrrrrrrrrrrrcCrk     ",
        "       krRRRRrRRRRrRRRRrRRRRrRRRRrRk    ",
        "      krrrrrrrrrrrrrrrrrrrrrrrrrrrrrk   ",
        "     krRRrRRRRrRRRRrRRRRrRRRRrRRRRrRRk  ",
        "    krrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrk ",
        "   krRRRRrRRRRrRRRRrRRRRrRRRRrRRRRrRRRRk",
        "   krrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrk",
        "   kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk",
        "     kwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwk  ",
        "     kWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWk  ",
        "     kwwwtttttttwwwwwwwwwwwtttttttwwwk  ",
        "     kwwwtggtggtwwwkkkkkwwwtggtggtwwwk  ",
        "     kWWWtggtggtWWkdddddkWWtggtggtWWWk  ",
        "     kwwwtttttttwwkdDDDdkwwtttttttwwwk  ",
        "     kwwwtggtggtwwkdDDDdkwwtggtggtwwwk  ",
        "     kWWWtggtggtWWkdDDDdkWWtggtggtWWWk  ",
        "     kwwwtttttttwwkdDDydkwwtttttttwwwk  ",
        "     kwwwfFfFfFfwwkdDDDdkwwfFfFfFfwwwk  ",
        "     kWWWWWWWWWWWWkdDDDdkWWWWWWWWWWWWk  ",
        "     ksssssssssssskdDDDdkssssssssssssk  ",
        "     kSSsSSsSSsSSskdDDDdksSSsSSsSSsSSk  ",
    ],
    colors: &[
        ('k', 0x3b2418),
        ('r', 0xc4513a),
        ('R', 0xa23c2e),
        ('c', 0xa79a8c),
        ('C', 0x7d7168),
        ('w', 0xd9a866),
        ('W', 0xb98548),
        ('t', 0x6d432a),
        (GLASS, 0x9fd6e4),
        ('d', 0x7a4a2b),
        ('D', 0x94603a),
        ('y', 0xf2cf5b),
        ('f', 0xe86a92),
        ('F', 0x4f9a45),
        ('s', 0x9a8f86),
        ('S', 0x776d66),
    ],
};

pub const PINE: Sprite = Sprite {
    rows: &[
        "       a       ",
        "      aba      ",
        "      abc      ",
        "     aabbc     ",
        "    aabbbcc    ",
        "     abbbc     ",
        "    aabbbcc    ",
        "   aabbbbbcc   ",
        "  aabbbbbbbcc  ",
        "    abbbbcc    ",
        "   aabbbbbcc   ",
        "  aabbbbbbbcc  ",
        " aabbbbbbbbbcc ",
        "aabbbbbbbbbbccc",
        "      tTT      ",
        "      tTT      ",
        "      tTT      ",
    ],
    colors: &[
        ('a', 0x5fae6a),
        ('b', 0x36814f),
        ('c', 0x215c43),
        ('t', 0x8a5a36),
        ('T', 0x653f27),
    ],
};

pub const OAK: Sprite = Sprite {
    rows: &[
        "        aaaaaa          ",
        "     aaaabbbbbbaa       ",
        "    aabbbbbbbbbbbba     ",
        "   aabbabbbbbbabbbbbc   ",
        "  aabbbbbbbbbbbbbbbbcc  ",
        " aabbbbbbbobbbbbbabbbcc ",
        " abbabbbbbbbbbbbbbbbbbc ",
        "aabbbbbbbbbbbabbbbbobbcc",
        "abbbbbobbbbbbbbbbbbbbbcc",
        "abbbbbbbbbabbbbbbbbbbccc",
        " bbbabbbbbbbbbbbabbbbcc ",
        " cbbbbbbbbbbobbbbbbbccc ",
        "  ccbbbbabbbbbbbbbbccc  ",
        "   cccbbbbbbbbbbcccccc  ",
        "     ccccbccttccccc     ",
        "          tTtTT         ",
        "          ttTTT         ",
        "          ttTTT         ",
        "          ttTTT         ",
        "         tttTTTT        ",
        "        tt tTT TT       ",
    ],
    colors: &[
        ('a', 0x9bd45f),
        ('b', 0x5fae4a),
        ('c', 0x3c8245),
        ('o', 0xf0a04a),
        ('t', 0x8f6039),
        ('T', 0x67422a),
    ],
};

pub const FENCE: Sprite = Sprite {
    rows: &["  ww      ", "  wW      ", "wwwWwwwwww", "WWwWWWWWWW", "  wW      ", "wwwWwwwwww", "WWwWWWWWWW", "  wW      ", "  wW      "],
    colors: &[('w', 0xc79059), ('W', 0x8c5c37)],
};

pub const PUMPKIN: Sprite = Sprite {
    rows: &["    g    ", "  ogGoo  ", " oOooOoo ", "ooOooOooO", "ooOooOooO", " oOooOoO "],
    colors: &[('o', 0xf39a3b), ('O', 0xc96a26), ('g', 0x5fae4a), ('G', 0x3c8245)],
};

pub const WHEAT: Sprite = Sprite {
    rows: &["  y   y  ", " yYy yYy ", " yYy yYy ", "  Y y Y  ", " gY Y Yg ", "  g g g  ", "  g g g  "],
    colors: &[('y', 0xf7d768), ('Y', 0xcf9b3a), ('g', 0x7aa748)],
};

pub const TURNIP: Sprite = Sprite {
    rows: &[" g  g  g ", " Gg g gG ", "  GgGgG  ", "   GGG   ", "  ppppp  ", "  pPPPp  "],
    colors: &[('g', 0x7fc65a), ('G', 0x4a9447), ('p', 0xe9a6d2), ('P', 0xb768a8)],
};

pub const CHICKEN: Sprite = Sprite {
    rows: &["     rr  ", "    wwww ", "w   wkwyy", "ww wwwwr ", "wwwwwwww ", " wWwwwww ", "  wwwww  ", "   y y   "],
    colors: &[('w', 0xfbf5e6), ('W', 0xd5c8b4), ('r', 0xd9463c), ('k', 0x33241c), ('y', 0xf0a93c)],
};

pub const CHICKEN_PECKING: Sprite = Sprite {
    rows: &["         ", "         ", "w  www   ", "ww wwwww ", "wwwwwwwrr", " wWwwwwkw", "  wwwww y", "   y y   "],
    colors: CHICKEN.colors,
};

/// Ores in the cut of the ground.
pub const ORES: [[u32; 2]; 5] = [
    [0xf5cf57, 0xb98328],
    [0xe58a5a, 0xa04e32],
    [0x7fe0ea, 0x3b8fb4],
    [0xd783ea, 0x8541ab],
    [0xb9c6d2, 0x74818f],
];
