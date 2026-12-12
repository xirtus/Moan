-- 07 The Prelude
--
-- Surge XT has a collection of built-in Lua helpers which we've developed as we made
-- Formula modulator do stuff. This will continue to expand as we see how people use this
-- functionality.
--
-- You can see the prelude by clicking on the Prelude tab in the bottom left of Formula
-- Editor. This will bring you to a read-only view of the Prelude, which is loaded in
-- every Surge XT instance.
--
-- In this example, we show two classes, a clock divider which divides the cycle
-- into different time signatures, and the AHD envelope in phase space. As you'd expect,
-- we create these objects in the init() block, then evaluate them during process().
--
-- If you have objects or functions you'd like to see added to the prelude, send us a
-- pull request, or hit us up on GitHub or Discord!


function init(state)
    -- We are tempo synced to a 1/4 note so make a note which beats once every two beats
    state.chalf = surge.mod.ClockDivider:new{ numerator = 1, denominator = 2 }
    -- And 5 times for every 4
    state.c54 = surge.mod.ClockDivider:new{ numerator = 5, denominator = 4 }

    -- Create a super tight envelope to chirp every other
    state.env = surge.mod.AHDEnvelope:new{ a = 0.1, h = 0.1, d = 0.1 }

    return state
end

function process(state)
    -- Make a beat long alternating pattern
    local cycle2 = state.cycle % 2
    local out = (cycle2 - 0.5) * 0.8

    -- Now grab the clock and tick it
    local chalf = state.chalf
    chalf:tick(state.cycle, state.phase)

    -- Add that square to the output
    out = out + chalf.phase * 0.2

    -- Then grab our 5-against-4
    local c54 = state.c54
    c54:tick(state.cycle, state.phase)

    out = out - c54.phase * 0.2

    -- Use the 5-against-4 clock to drive the envelope for a chirplet
    out = out + state.env:at(c54.phase) * 0.8

    state.output = out

    return state
end