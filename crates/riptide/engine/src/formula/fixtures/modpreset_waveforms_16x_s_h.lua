--[[
    This is a Formula version of the S&H LFO waveform, with 16 independent outputs in one LFO.

    Useful if you need to save LFO slots.
]]--

function init(state)
    -- We'll increment this counter to trigger the sample and hold.
    state.counter = -1

    state.last_val1 = {}
    state.last_val2 = {}
    state.output = {}

    for i = 1, 16 do
        state.last_val1[i] = 0
        state.last_val2[i] = 0
    end

    return state
end

function process(state)
    local cycle = state.cycle

    -- When cycle outruns counter, generate a new value and up the counter to the current cycle.
    -- This is using the exact same correlated noise math that the standard S&H LFO does.
    if cycle ~= state.counter then
        for i = 1, 16 do
            local corr = state.deform
            local corr_abs = abs(corr) * 0.8

            corr_abs = (2 * corr_abs - corr_abs * corr_abs)

            corr = math.sign(corr) * corr_abs

            local m = 1 / sqrt(1 - corr_abs)
            local rnd = random() * 2 - 1

            state.last_val2[i] = rnd * (1 - corr_abs) - corr * state.last_val2[i]
            state.last_val1[i] = state.last_val2[i] * (1 - corr_abs) - corr * state.last_val1[i]

            state.output[i] = state.last_val1[i] * m
        end

        state.counter = cycle
    end

    return state
end