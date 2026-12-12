--[[
    This formula outputs 16 saw waves, each at a different speed.

    When Rate Spread is centered they’re perfectly synced.
    Changing it increases the spread between them, speeding up or slowing down each successive output.
]]--

function init(state)
    state.labels = { deform = "Rate Spread" }

    return state
end

-- Odd outputs speed up, even outputs slow down (or vice versa).
-- So we need to discern odd or even.
local function polarity(input)
    if input % 2 >= 1 then
        return 1
    else
        return -1
    end
end

function process(state)
    local deform = state.deform
    local phase = state.phase
    local intphase = state.intphase

    -- This determines how much each output deviates from the nominal rate when the deform slider moves.
    local spread = {}
    for i = 1, 16 do
        spread[i] = math.pow((1 + i/10), deform * polarity(i))
    end

    -- Now we need 16 phase accumulators like state.phase, at rates determined by the above.
    local phases = {}
    for i = 1, 16 do
        phases[i] = (phase * spread[i] % 1 + intphase * spread[i]) % 1
    end

    -- The phasor is a saw already, we just need to scale it up.
    local saw = {}
    for i = 1, 16 do
        saw[i] = 1 - phases[i] * 2
    end

    state.output = saw

    return state
end