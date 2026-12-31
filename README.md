# Two-up

Two pennies go up into the evening sky. Everyone around the ring holds their
breath. Heads? Tails? One of each, and up they go again!

Two-up is the coin game of Australia's goldfields, its soldiers and its Anzac
Days, here in the terminal and played for matchsticks. No money, no house, no
cut, and the pennies are fair.

Start it with `./play.sh` (needs Rust 1.88 or newer). `?` shows how to play.

## How it plays

- **Bet** on heads or tails against the others around the ring, even money.
- **Take the kip**, the wooden bat, when it comes to you. Every heads doubles
  your matches in the center, tails loses them all, and you may not take them
  out before three heads in a row. Then: take them, or spin again?
- **Four places:** the diggings, a rest camp behind the lines, the bush ring
  outside Kalgoorlie, and Anzac Day today.

## True to the real game

From the New South Wales rules: tails up on the kip, the crosses on the tails
side, the clockwise kip, odds thrown again, no taking the center before three
heads, tails losing the center and the kip, and "barred" and "no spin" for a
bad throw. In social games there nobody may take a cut, and nobody does here.

Ours: matches for money, the marker for the throw, 30 throws a night, the most
you may bet (20), and the people and their talk, who are all invented. Loans
from the boxer are real enough: the War Memorial's account has him lending to
players who were broke.

## Sources

- [Two-up rules](https://www.nsw.gov.au/sites/default/files/noindex/2025-06/two-up-rules.pdf)
  and [fact sheet FS3098](https://www.nsw.gov.au/sites/default/files/noindex/2025-01/fs3098-two-up-factsheet.pdf),
  Liquor & Gaming NSW
- [Two-up as played by 2/12th Commando Squadron](https://www.awm.gov.au/articles/encyclopedia/two_up/howto)
  and [Two-up](https://www.awm.gov.au/articles/encyclopedia/two_up), Australian War Memorial
- [Two-up](https://en.wikipedia.org/wiki/Two-up), Wikipedia: goldfields,
  Kalgoorlie, 1983 and 1798

They differ on who calls "Come in, spinner!" (boxer or ringkeeper), on how high
a throw must go (two meters above the head, or ten feet), and on whether the
boxer takes a commission.

## For developers

`cargo test`; `python3 tools/try.py` plays a night in a pseudo terminal;
`tools/shots.sh 100x30` makes pictures of the main moments (needs numpy and
Pillow). `LOG_LEVEL=debug` logs to standard error. Best nights are kept in
`$XDG_STATE_HOME/two-up` (`~/.local/state/two-up`; `%LOCALAPPDATA%` on
Windows). The code was written with Claude. MIT.
