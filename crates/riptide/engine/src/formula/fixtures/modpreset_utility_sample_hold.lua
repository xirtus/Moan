--[[
    Sample & Hold

    Captures and holds the input signal once per cycle, triggered by the internal oscillator or DAW/host songpos.

    To use, modulate the Input slider with a signal you want to sample and hold.
]]

function init(state)
    -- Config
    state.clockmode = 1 -- Use the LFO rate as the clock (1) or the DAW/host song position otherwise

    -- Shared table namespace
    shared[state.lfo_id] = shared[state.lfo_id] or {}
    local ns = shared[state.lfo_id]

    -- Setup shared data
    if not ns.init then
        ns.init = true

        -- Rate slider to clock numerator/denominator
        ns.LOG_4_3 = math.log(4 / 3, 2)
        ns.LOG_3_2 = math.log(3 / 2, 2)

        function ns:rate_to_clock(rate)
            local i = math.floor(rate)
            local f = rate - i
            local exp, n, d = i, 1, 1

            if math.abs(f - ns.LOG_4_3) < 1e-4 then
                n, d, exp = 1, 3, exp + 2
            elseif math.abs(f - ns.LOG_3_2) < 1e-4 then
                n, d, exp = 3, 1, exp - 1
            end

            if exp >= 0 then
                return n * 2 ^ exp, d
            else
                return n, d * 2 ^ -exp
            end
        end
    end

    -- Initialize state variables
    state.held = 0
    state.osc_int, state.osc_frac = 0, 0
    state.clock = surge.mod.ClockDivider:new{ numerator = 1, denominator = 1 }

    state.labels = { amplitude = "Input" }
    state.use_amplitude = false

    return state
end

function process(state)
    local input = state.amplitude
    local clock = state.clock

    -- Shared table namespace
    shared[state.lfo_id] = shared[state.lfo_id] or {}
    local ns = shared[state.lfo_id]

    -- Update ClockDivider with the current cycle and phase depending on clockmode
    if state.clockmode == 1 then
        -- Internal oscillator, one cycle per step
        if not state.dt or state.last_rate ~= state.rate then
            state.last_rate = state.rate
            state.dt = state.block_size / state.samplerate * (2 ^ state.rate)
        end
        state.osc_frac = state.osc_frac + state.dt
        while state.osc_frac >= 1 do
            state.osc_frac = state.osc_frac - 1
            state.osc_int = state.osc_int + 1
        end
        clock:tick(state.osc_int, state.osc_frac)
    else
        if state.last_rate ~= state.rate then
            state.last_rate = state.rate
            clock.numerator, clock.denominator = ns:rate_to_clock(state.rate)
        end
        local fsp = math.floor(state.songpos)
        clock:tick(fsp, state.songpos - fsp)
    end

    -- Output
    if clock.newbeat then
        state.held = input
    end

    state.output = state.held

    return state
end