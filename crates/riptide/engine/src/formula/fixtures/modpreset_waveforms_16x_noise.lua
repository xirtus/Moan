--[[
    This is a Formula version of the Noise LFO waveform, with 16 independent outputs in one LFO.

    Useful if you need to save LFO slots.
]]--

function init(state)
    -- At the onset we want to already be gliding from and to somewhere random.
    -- So we init with two arrays of 16 random values.
    state.nextval = {}
        for i = 1, 16 do
            state.nextval[i] = math.random()
        end

    state.priorval = {}
        for i = 1, 16 do
            state.priorval[i] = math.random()
        end

    -- We will increment this to cycle the sample and hold.
    state.counter = -1

    return state
end

function process(state)
    local cycle = state.cycle
    local phase = state.phase

    -- This won't be true for the first cycle since our cycle inits to 1 and intphase starts from 0.
    -- So first pass we're just gliding from our init prior to next. Once intphase reaches 1, save next
    -- to prior, generate a new next, and up the counter. Repeat each time intphase rolls over.
    if cycle ~= state.counter then
        state.priorval = state.nextval
        state.nextval = {}
        for i = 1, 16 do
            state.nextval[i] = math.random()
        end
        state.counter = state.cycle
    end

    -- Here's the glide. It just goes linearly from prior to next, which gives a more jagged
    -- waveform than the C++ code used for the proper noise LFO. But it still sounds surprisingly smooth
    -- on most params, and is decently cpu-efficient.
    local noise = {}
    for i = 1, 16 do
        noise[i] = ((state.nextval[i] - state.priorval[i]) * phase + state.priorval[i]) * 2 - 1
    end

    state.output = noise

    return state
end