-- 04 Vector Valued Formulae
--
-- One of the biggest new features in the Surge XT modulation system is that some
-- modulators can be vectors. This is represented by the hamburger icon on the modulator
-- button, which is a dropdown menu list of all outputs that a modulator has, which can
-- then be independently bound as modulation paths.
-- The Alternate and Random modulators have this feature by default.
--
-- Formula modulator can have up to 8 outputs, and those outputs can all be calculated
-- in a single process() block. This allows you to create formula modulators which do
-- things like control multiple pitches, filter settings and so on, from within one
-- coherent calculation. There are two things you need to do to make this happen:
--
-- First, your state.output variable needs to become an array instead of a single float.
-- Remember: Lua array indices start at 1, not 0! Secondly, you need to assign each
-- vector output to a modulation target by pressing the hamburger button, selecting the
-- output, and assigning it to a target as per usual.
-- This patch has done that, so if you right click on "FORM 1.1" you will see modulations
-- from each index.
--
-- We follow in the same spirit as in Tutorial 3 - playing a melody, except here we play
-- a set of melodies assigned from outputs 1, 2 and 3 to each of the three oscillators we
-- have set up, then output a slow filter sweep on output 4.
--
-- In this patch, we also use the 'Rename modulator' capability in order to change the
-- the modulator names from "FORM x.y" to something more descriptive. If you open the
-- Mod List by pressing the "List" button or if you right-click any source or target,
-- you will see both the renamed alias and the original name.

function init(state)
    state["m0"] = { 0, 3, 5, 7, -2, 0 }
    state["m1"] = { 7, 9, 0, 0, 5, 7, -2 }
    state["m2"] = { 3, 5, 4, 10 }

    return state
end

function process(state)
    -- Index into each note with cycle
    local cycle = state.cycle

    -- Wrap that cycle for each set of notes and add 1
    -- Remember, Lua has 1-based indexing!
    local m0p = cycle % #state["m0"] + 1
    local m1p = cycle % #state["m1"] + 1
    local m2p = cycle % #state["m2"] + 1

    -- Create the three outputs which are mapped to pitch
    local res = {}
    res[1] = state["m0"][m0p] / 12.0
    res[2] = state["m1"][m1p] / 12.0
    res[3] = state["m2"][m2p] / 12.0

    -- Add a simple slow triangle as the fourth output
    local longphase = (cycle % 8 + state.phase) / 8 * 2 - 1
    res[4] = (longphase > 0 and longphase or -longphase) * 2 - 1

    state.output = res

    return state
end