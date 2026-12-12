--[[
    Stepped Sine LFO

    Quantizes a sine wave to N levels.
]]

function init(state)
    -- Setup
    local steps = math.floor(2 + (state.deform + 1) * 15) -- 2 .. 32
    state.labels = { deform = "Steps: " .. steps }

    return state
end

function process(state)
    local steps = math.floor(2 + (state.deform + 1) * 15) -- 2 .. 32
    local sine = math.sin(2 * math.pi * state.phase)
    local res = math.floor((sine + 1) / 2 * steps) / (steps - 1) * 2 - 1
    res = math.max(-1, math.min(1, res))

    state.output = res

    return state
end