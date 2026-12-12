--[[
    Burst Retrigger

    Randomly triggers Amp and Filter EGs on each LFO cycle.
    The number of retriggers per cycle follows a Poisson distribution controlled by the Lambda slider,
    gated by a Bernoulli trial controlled by the Probability slider.
    LFO does not have to be assigned to any target for the retriggers to work.
]]

function init(state)
    -- Setup
    state.retrigger_count = 0
    state.retrigger_index = 0
    state.retrigger_times = {}
    state.clock = surge.mod.ClockDivider:new{ numerator = 1, denominator = 1 }

    state.labels = { phase = "Lambda", deform = "Probability" }
    state.use_amplitude = false
    state.use_envelope = false

    return state
end

function process(state)
    local lambda = 0.125 + state.startphase * 7.875
    local p = (state.deform + 1) * 0.5

    -- Clock
    state.clock:tick(state.intphase, state.phase)

    if state.clock.newbeat then
        if math.random_bernoulli(p) == 1 then
            state.retrigger_count = math.min(math.random_poisson(lambda), 8)
        else
            state.retrigger_count = 0
        end
        state.retrigger_index = 0
        state.retrigger_times = {}
        for i = 1, state.retrigger_count do
            state.retrigger_times[i] = math.random()
        end
        table.sort(state.retrigger_times)
    end

    -- Retrigger
    if state.retrigger_index < state.retrigger_count then
        local next_time = state.retrigger_times[state.retrigger_index + 1]
        if state.phase >= next_time then
            state.retrigger_AEG = true
            state.retrigger_FEG = true
            state.retrigger_index = state.retrigger_index + 1
        end
    end

    state.output = 0

    return state
end