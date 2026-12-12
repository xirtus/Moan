-- 10 Example - Both Time and Space
--
-- Oh let the sun beat down upon my face
-- And the stars fill my dream
--
-- This one is left as a bit of an exercise to the reader. There's a few tricks
-- 1. Both scenes have independent formula modulators
-- 2. Scene A is the music, scene B is the 'drums'
-- 3. The clock divider ratios matter a lot


function init(state)
    state.c12 = surge.mod.ClockDivider:new{ numerator = 12, denominator = 3 }
    state.c06 = surge.mod.ClockDivider:new{ numerator = 6, denominator = 1.5 }
    state.c08 = surge.mod.ClockDivider:new{ numerator = 8, denominator = 12 }
    state.lead = { 0, -5, -4, -4, -3, -3, -2, -2 }
    state.priorbeat = -1

    return state
end

function process(state)
    local p = state.phase
    local c = state.cycle

    -- outputs are
    -- 1: square pulse for the bass
    -- 2: pitch for the bass
    -- 3: square pulse for the melody
    -- 4: pitch for the melody
    -- 5: saw across 1

    local c12 = state.c12
    c12:tick(c, p)

    local c06 = state.c06
    c06:tick(c, p)

    local c08 = state.c08
    c08:tick(c, p)

    local b = c12.ibeat

    local fourphase = (state.phase * 4) % 1
    local fp5 = (0.5 - fourphase) * 2
    local newbeat = (b ~= state.priorbeat)
    state.priorbeat = b

    local val = { 0, 0, 0, 0, 0 }

    -- The bass pattern is alternating outputs, so use a square wave on 0
    val[1] = (c06.ibeat % 2 == 0) and (c06.ibeat == 4 and 0.8 or 1) or 0
    val[2] = c06.ibeat >= 4 and -1 or 0
    val[3] = c08.phase < 0.5 and 1 or 0
    val[4] = state.lead[c08.ibeat + 1] / 12

    if c06.ibeat < 3 then
        local cp = c06.phase
        val[5] = cp < 0.5 and 1 - 2 * cp or 0
    end

    state.output = val

    return state
end