--[[
    Random Walk
]]

function init(state)
    -- Config
    state.pull_factor = 0.05 -- centering pull toward zero (higher is less drift)

    -- Setup
    state.output = 0
    state.position = 0
    state.slewed = 0
    state.sec_per_block = state.block_size / state.samplerate
    state.clock = surge.mod.ClockDivider:new{numerator = 1, denominator = 1}

    state.labels = { phase = "Slew", deform = "Jump Size" }
    state.use_amplitude = false

    return state
end

function process(state)
    local rate_hz = 2 ^ state.rate
    local period = 1 / rate_hz
    local beat_period = period * state.clock.denominator / state.clock.numerator
    local slew_factor = state.startphase
    local slew_time = math.max(1e-6, beat_period * slew_factor)

    state.clock:tick(state.intphase, state.phase)
    if state.clock.newbeat then
        local delta = (math.random() * 2 - 1) * state.deform
        local pull = -state.position * state.pull_factor
        state.position = math.max(-1, math.min(1, state.position + delta + pull))
    end

    -- Output
    state.slewed = state.slewed + (state.position - state.slewed) * (1 - math.exp(-state.sec_per_block / slew_time))
    state.output = state.slewed * state.amplitude

    return state
end