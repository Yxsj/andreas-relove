# Andrea's ReLove

A story-friendly GTA VI mod: Andrea takes Lucia's place, dressed for each scene. Version 1.2.0, made from Mandy's ReLove 1.4.1.

What it does. It has been played in the game by one person, for a few hours, not through the whole story:

- Andrea's own face, body and facial animation, from the game's own model of her.
- She talks to people, fights and dodges as Lucia does. The voice is still Lucia's: the mod does not change any audio.
- Hairstyles, hair colours and make-up from the salon, the mirror and the story show on Andrea, and six more of her own hairstyles can be chosen there.
- Andrea and Lucia change places: in the story, in their names, in the phone and on the map.
- The outfit each moment of the story calls for: work, formal, sleep, disguises and everyday clothes.
- Her 35 outfits of the game, by number.
- Training Shows: the relief of the game's muscles on her skin, at the current level of Lucia's training.

## DISCLAIMER

- This is a free, unofficial fan project. It is not affiliated with, endorsed by or sponsored by Rockstar Games or Take-Two Interactive. Grand Theft Auto and its characters belong to their owners.
- It contains no models, pictures or audio of the game. It has its own code, the numbers that identify pieces and places the game already has, and a few bytes used only to recognise the supported game version.
- It does not include, link to or help to obtain the game. You need your own copy.
- It is for the story mode only. It does not touch online play and gives no advantage over other players.
- The PowerShell scripts in `tools` are optional helpers from the original authors that generated parts of the source. They are not part of the compiled mod, and you do not need to run them.
- It is provided as it is, without warranty. Back up your saves and use it at your own risk.

If you own any of the material and have a concern, please open an issue.

## The menu

In VISE's menu (F4 or Insert), Extensions & Custom Menus, the page **Andrea's RL**:

- **Reset Hair**: Andrea's own hair and brows again, without make-up.
- **Reset Outfit**: Andrea's own outfit, the one of `lucia_look`.
- **Swap Names**: Andrea and Lucia change names in the game's texts. On at first.
- **Andrea's Letter on the Map**: her letter in place of Lucia's L. On at first.
- **Training Shows**: the relief of the game's muscles on Andrea, at the current level of Lucia's training. Off: no relief is added; outfits keep what the game gives them. On at first (`fitness` in the settings).
- **Affection**: the heart (hug, kiss) between Jason and Andrea, as with Lucia: the game's condition on Lucia's model answers yes for her. Tried in the game by one person. On at first (`affection` in the settings).
- **Feminine Walks**: the game's generic feminine walks; off, she moves as Lucia. On at first.

It uses no key of its own. Everything else is in `andrea-relove.ini`, written beside the mod on the first run and explained there.

## Her outfits

`lucia_look` in `andrea-relove.ini` takes 0 to 34. Change the number, save the file, wait 5 seconds, press Reset Hair and then Reset Outfit. Without Reset Hair she keeps the hair and make-up of the outfit before. After a restart of the game Lucia's everyday wardrobe is back: press Reset Outfit again, or set `lucia_clothes = off` to keep the outfit all the time.

A few of them have blood, wounds or dirt (9, 28 and 33). Those go away with the outfit.

## Her hairstyles

The game cannot list Andrea's hairstyles, so a hairstyle of the game stands for each one. They are free while Lucia is Andrea.

| Chosen in the salon or the mirror | Stands for (piece) | Andrea wears (piece) |
|---|---|---|
| Andrea Default | `8f9032d6` | the hair of the outfit chosen in `lucia_look`: `ec0721bf` with 0 |
| Messy Ponytail & Bangs | `f2dd4d8d` | `062c9306` |
| Long High-Volume Center Part | `c803c0b1` | `274607d2` |
| Wavy High Ponytail & Braids | `0532d9d4` | `759da82d` |
| High Loose Bun & Wavy Framing | `75e3010b` | `bfd7d489` |
| Curly Bun & Framing | `f95f2035` | `e7f752cb` |
| High Top Knot & Bangs | `e2fdc745` | `3331fb97` |

Andrea has no make-up of her own, eyeliner included, in any of her outfits: she wears only what the salon, the mirror or the story puts on her. The make-up called **Andrea Default** is no make-up. Reset Hair and Reset Outfit put none back.

The names and the pictures are the game's, so they are close to what she wears, not the same. Four hairstyles of the game cannot be had for themselves while Lucia is Andrea: Messy Ponytail & Bangs, Long High-Volume Center Part, Wavy High Ponytail & Braids and High Loose Bun & Wavy Framing.

## Changes

- 1.2.0: the switch Affection, for the heart between Jason and Andrea.
- 1.1.1: the level follows Lucia's training statistics, not only what the game puts on her.
- 1.1.0: Training Shows is back, for Andrea.
- 1.0.1: Andrea has no make-up or eyeliner of her own any more. Taken off or changed, hers no longer comes back.
- 1.0.0: first version.

## Known limits

- The voice, the gestures and the spoken subtitles are Lucia's. The walks are the game's generic ones, not Andrea's own.
- Where Andrea appears in the story she is shown as Lucia, always in Lucia's default outfit, also in a scene that wants her in combat gear, in a dress or wounded. In an outfit the game puts together, she can sometimes look like the one you play.
- That Andrea of the story has Lucia's voice, health and way to fight, as the game keeps them by model. If a mission gets stuck, set `lucia = lucia`, load again, and go back after it.
- Level 5 of the game's table (the strongest relief) needs muscle 100 AND weight 40; with more weight it gives a lower level. A new level is meant to show a few seconds after the statistic. The switch is meant to act at once, but the relief may only follow at the next change of outfit.
- Training Shows has been seen in the game at the strongest level only. Her volume is only what the game's own muscle piece gives; the grown shape, the weight pieces and the hip width of Mandy's ReLove are not for her. An outfit of the story keeps what it brings.
- A wig or a hat of the story can show her hair through it.
- After changing `lucia_look` without Reset Outfit, a wound that Lucia has too can stay.
- Eyeliner and nail polish bought in Leonida Outfitters may not show.
- With Leonida Outfitters, buying one or two of the garments of her outfit 0 by themselves can make them disappear, and three or more can bring Lucia's everyday clothes. Press Reset Outfit once before buying them.
- If something goes wrong with Andrea's model, `lucia_body = own` goes back to Lucia's model in Andrea's look, from the next load.
- Only for the Xbox version 1.0.2.1 with VISE. On any other game version the mod finds that the code differs and stays off.

## Install

Only one of Andrea's ReLove and Mandy's ReLove can run at a time.

1. Back up your saves.
2. If you have Mandy's ReLove: with the game closed, move `mandy-love.asi` from `plugins` into `plugins\.disabled`, and `mandys-relove-reset.luau` out of `scripts`. Keep both.
3. Copy `dist/plugins/andrea-relove.asi` into the `plugins` folder of VODKA, and `dist/scripts/andreas-relove-reset.luau` into `scripts`. The second is for the page Andrea's RL; the rest works without it.
4. Load your save, look at her, and save in a **new slot**.

A save made with Mandy can be loaded: Mandy's body and hair are left out of each outfit when it is worn. To go back to Mandy, do the opposite with the old save.

## Removing the mod

Do not just delete the file: your save has Andrea's body in it, and without the mod Lucia could be left without a body. If that already happened, put the mod back and follow these steps.

1. Back up your saves.
2. Set `mod = off` in `andrea-relove.ini`, with the game closed. If the file is not there, start the game once with the mod, close it, and look again.
3. Load your save and play as Lucia. Wait about a minute, then change her clothes at the wardrobe.
4. Open `andrea-relove.log`, beside the mod, and find the last line with `removal:`. It must say the body is `Lucia's own`. If it does not, change her clothes again and look once more.
5. Save in a new slot, close the game and remove the two files.

Do not go by how she looks: with the mod there she looks right also when a save made then would not be clean. Her hairstyle and make-up go back to Lucia's own.

## Build

`cargo build --release --locked` (Rust; with the GNU toolchain, MinGW-w64 in the PATH). Rename `target/release/andrea_relove.dll` to `andrea-relove.asi`.

## Licence and credits

GPL-3.0-or-later, see `LICENSE`. You may use, change and share it, with the source and these credits kept.

- **Mandy's ReLove** 1.4.1: the mod this one is made from.
- [Protagonist Swap Mod](https://github.com/Sweet-Victory/protagonist-swap-mod) by Sweet-Victory: the mod Mandy's ReLove is based on.
- [Mandy Love](https://github.com/Cosatal/Mandy-love) by Cosatal: the Mandy-only version.
- **KLVS and Z-ROX**: the item tables in `src/zrox.rs`, see `NOTICE-Z-ROX.md`.
- [Modmee Character Editor](https://github.com/Modmee/modmee-character-editor): the way clothes are put on another character.
- Darner (TrustNo1 and contributors): the hooks in `src/hook.rs`.
- Menyoo DX12 (joeplenty): the character keys.

Thanks from Mandy's ReLove, for the reports, help and suggestions: Ashcrow0, StechnerX, LouislordtoA9, sandersonie-bit, SireRoxas, llamamanguysays, NavishCL, StaticalstarYT, hammadhtareen-arch, EndoStaticYT, minus10intelligence, tmntanno, Guanzhw, nickolasdeluca, mcmax92, manderson1356, Wesker, meisterinno, ghoeress, momen, gqsak, DrDrinks, Zansteria, frankjsl1998 and iRiddler.
