//! What people say, and what the places are.

pub struct Place {
    pub name: &'static str,
    pub when: &'static str,
    pub line: &'static str,
    pub about: &'static [&'static str],
    /// The others around the ring, clockwise from the person playing.
    pub players: [&'static str; 4],
}

pub const PLACES: [Place; 4] = [
    Place {
        name: "The Diggings",
        when: "a goldfield, 1850s",
        line: "Dusk on the goldfield. Tools down, lamps up, pennies out!",
        about: &[
            "By the 1850s two-up was being played with two coins on the",
            "goldfields of Australia's eastern colonies, and it spread with",
            "every new rush. It probably grew out of cross and pile, an old",
            "English and Irish coin game. In 1798 a judge in Sydney had",
            "already noted how fond the convicts were of that one.",
        ],
        players: ["Paddy", "Nell", "Long Tom", "Old Wick"],
    },
    Place {
        name: "Behind the Lines",
        when: "near Ypres, 1917",
        line: "A quiet night at the rest camp. Somebody has two pennies.",
        about: &[
            "Australian soldiers played two-up all through the First World",
            "War. A photograph in the Australian War Memorial shows a game",
            "near Ypres in 1917. That is why it is still played on Anzac",
            "Day, April 25, when Australia and New Zealand remember those",
            "who served.",
        ],
        players: ["Bert", "Curly", "Snow", "Lofty"],
    },
    Place {
        name: "The Bush Ring",
        when: "outside Kalgoorlie",
        line: "Red dirt, a tin shed and not a breath of wind. Good tossing!",
        about: &[
            "Out in the bush near Kalgoorlie, Western Australia, stands the",
            "most famous two-up ring of all, with its shed of corrugated",
            "iron. For years a lookout, called a cockatoo, warned of the",
            "police. In 1983 the game there became legal, and Bill Donovan,",
            "aged 95, made the first legal toss.",
        ],
        players: ["Marge", "Sparrow", "Big Col", "Dusty"],
    },
    Place {
        name: "Anzac Day",
        when: "a town in New South Wales, today",
        line: "The march is over, the flags are up, and the ring is open.",
        about: &[
            "In New South Wales two-up is allowed on just three days of the",
            "year: Anzac Day, Victory in the Pacific Day, and Remembrance",
            "Day after noon. Broken Hill has a license for all year. Every",
            "bet must go back to the players: nobody may take a cut. Nobody",
            "takes one in this game either.",
        ],
        players: ["Priya", "Jack", "Aunty Jo", "Theo"],
    },
];

pub const HELP: &[&str] = &[
    "Two pennies go up. Everyone bets on how they land.",
    "",
    "HEADS  both polished sides up        TAILS  both white crosses up",
    "ODDS   one of each: nothing is won or lost, throw again",
    "",
    "AT THE RING   Bet on heads or tails against another player, at even",
    "              money. Nobody takes a cut, and the pennies are fair.",
    "THE KIP       The kip is the wooden bat the pennies are thrown from.",
    "              It goes around the ring. When it is offered to you,",
    "              take it and be the spinner!",
    "THE SPINNER   Put matches in the center. Every heads doubles them.",
    "              Tails loses them all, and the kip. You can't take them",
    "              out before you throw THREE heads in a row. After that,",
    "              toss the kip and take them, or keep on spinning!",
    "THE THROW     Press Space with the marker in the bright part. Too low",
    "              or too wild, and the ringkeeper bars it: throw again.",
    "",
    "You start with 20 matches and the ring closes after 30 throws.",
];

pub const NEWS: &str = "All matches, no money: we play for fun.";

pub fn heads(run: u32) -> &'static str {
    match run {
        0 | 1 => "\"Heads! Heads it is!\"",
        2 => "\"Heads again! That's two in a row!\"",
        3 => "\"HEADS! Three in a row!\"",
        4 => "\"Heads! Four of them! Would you believe it!\"",
        _ => "\"HEADS! They'll be talking about this one for years!\"",
    }
}

pub const CHATTER: [&str; 12] = [
    "\"I had a dream about two crosses last night.\"",
    "\"It's all in the wrist, they say. It isn't.\"",
    "\"My lucky hat has never let me down. Except yesterday.\"",
    "\"Tails are due!\" \"The pennies don't know that.\"",
    "\"Heads never came four times on a Tuesday.\" \"It's Thursday.\"",
    "\"Stand back, give the spinner some air!\"",
    "\"I always back tails. Somebody has to.\"",
    "\"Who's got a match?\" \"Everyone, mate. That's the game.\"",
    "\"Watch the high one. The high one always lies.\"",
    "\"Quiet, the pennies are thinking.\"",
    "\"One of these days I'll throw ten heads.\"",
    "\"I'm not nervous. I always chew my hat.\"",
];

pub fn rank(result: i32) -> &'static str {
    match result {
        ..0 => "You owe the boxer. He says it can wait until next time.",
        0..10 => "Enough to light one small fire. It was a good night anyway!",
        10..20 => "A little lighter than you came, and a good story to tell.",
        20..35 => "You go home ahead. Quietly pleased, hat at an angle.",
        35..60 => "A fine night! They'll want those back next time.",
        60..120 => "Your pockets rattle all the way home!",
        _ => "You cleaned out the ring! They're lighting the stove with rocks.",
    }
}
