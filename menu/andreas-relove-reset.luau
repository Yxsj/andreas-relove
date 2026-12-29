--!strict
-- Andrea's ReLove (based on Mandy's ReLove): the mod's own page, "Andrea's RL", in VISE's menu (F4 or
-- Insert, Extensions & Custom Menus). Goes in VODKA's `scripts` folder, beside VISE's `lib`. It only
-- puts the page there: the mod (plugins/andrea-relove.asi) reads what is pressed from the file VISE's
-- menu writes, and does it once. The two resets only work while the mod is on and Lucia is Andrea.
-- Nothing is drawn: the page is VISE's own.
--
-- The switches are for the settings `names`, `map_letter`, `fitness`, `affection` and `anim_own` of andrea-relove.ini. VISE's
-- menu takes a switch's state only the first time it sees it, and keeps its own from then on: so they
-- are put in once the mod says how the settings are, and never written again.

local MenuBridge = require("menu_bridge")

local bridge = MenuBridge.new()
local page = bridge:add_menu("andreas_relove", "Andrea's RL", "Andrea's ReLove: give Andrea her own look back, and choose what shows as hers.")
page:add_action(
    "reset_hair",
    "Reset Hair",
    "Andrea's own hair, brows and make-up again, in place of the salon's and the mirror's. A new visit to the salon or the mirror goes on her again."
)
page:add_action(
    "reset_outfit",
    "Reset Outfit",
    "Andrea's own outfit (lucia_look in andrea-relove.ini) in place of the clothes she wears now. New clothes from the wardrobe, a shop or the story go on her again."
)
bridge:sync(true)

-- Where the mod says how its settings are: "ANDR", at +16 the switches, at +20 the walks'.
local BOARD = 0x414E44520000
local MARK = 0x52444E41

-- The switches, as the mod has them (4: it says so, 1: names, 2: the letter, 8: her training shows, 16: affection).
local switches = false
-- The walks' (64: the mod says so, 1: on).
local anim_switch = false

local function put_switches()
    if switches and anim_switch then
        return
    end
    local ok, said = pcall((vise :: any).memory.read, BOARD, 32)
    if not ok or said == nil or buffer.readu32(said, 0) ~= MARK then
        return
    end
    local on = buffer.readu32(said, 16)
    if not switches and bit32.btest(on, 4) then
        switches = true
        page:add_toggle(
            "names",
            "Swap Names",
            "On: Andrea and Lucia change names in the game's texts and prompts. Off: the game's own names; only the looks change. Needs swap_places = on in andrea-relove.ini.",
            bit32.btest(on, 1)
        )
        page:add_toggle(
            "map_letter",
            "Andrea's Letter on the Map",
            "On: Andrea's letter in place of Lucia's L. Off: Lucia's L stays. Needs swap_places = on in andrea-relove.ini.",
            bit32.btest(on, 2)
        )
        page:add_toggle(
            "fitness",
            "Training Shows",
            "On: the relief of the game's muscles shows on Andrea, at the current level of Lucia's training. Off: no relief is added; outfits keep what the game gives them.",
            bit32.btest(on, 8)
        )
        page:add_toggle(
            "affection",
            "Affection",
            "On: the heart (hug, kiss) between Jason and Andrea, as with Lucia. Off: the game's own.",
            bit32.btest(on, 16)
        )
    end
    local anim = buffer.readu32(said, 20)
    -- After the other two, so that the rows are always in the same order.
    if switches and not anim_switch and bit32.btest(anim, 64) then
        anim_switch = true
        page:add_toggle(
            "anim_own",
            "Feminine Walks",
            "On: Andrea stands, walks, runs and sneaks with the game's generic feminine animations. Off: she moves as Lucia.",
            bit32.btest(anim, 1)
        )
    end
end

vise.on_tick(function(_dt: number)
    -- Put in again until VISE's menu has it (it may not be there yet at the start).
    put_switches()
    bridge:sync()
end)
