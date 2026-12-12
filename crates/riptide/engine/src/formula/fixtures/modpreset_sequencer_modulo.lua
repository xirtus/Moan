--[[
    Modulo Sequencer

    Inspired by the "modulo" VCV Rack module by azrrik
    https://library.vcvrack.com/az/modulo
    https://github.com/azrrik/az-vcv/tree/master

    Selects pitches from a table by advancing a counter, multiplying it by the
    Step value, and wrapping the result modulo Length.

    The longest and most varied sequences are typically produced when
    Length, Step, and the number of pitches in the table are different
    prime numbers.
]]

function init(state)
    -- Config
    state.pitches = { 0, 2, 4, 5, 7, 9, 11 } -- Pitch table, in semitones
    state.retrigger_envelopes = true -- Retrigger AEG/FEG envelopes on each step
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

    -- Labels
    local length = 2 + math.floor(state.startphase * 30 + 0.5) -- 2..32
    local step = 1 + math.floor((state.deform + 1) * 0.5 * (length - 2) + 0.5) -- 1..length-1
    local offset = math.floor(state.amplitude * length + 0.5) % length -- 0..length-1
    state.labels = { phase = "Length: " .. length, deform = "Step: " .. step, amplitude = "Offset: " .. offset }

    -- Initialize state variables
    state.osc_int, state.osc_frac = 0, 0
    state.clock = surge.mod.ClockDivider:new{ numerator = 1, denominator = 1 }

    state.clamp_output = false
    state.use_amplitude = false

    return state
end

function process(state)
    -- Controls
    local length = 2 + math.floor(state.startphase * 30 + 0.5) -- 2..32
    local step = 1 + math.floor((state.deform + 1) * 0.5 * (length - 2) + 0.5) -- 1..length-1
    local offset = math.floor(state.amplitude * length + 0.5) % length -- 0..length-1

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
        if state.last_clock_rate ~= state.rate then
            state.last_clock_rate = state.rate
            clock.numerator, clock.denominator = ns:rate_to_clock(state.rate)
        end

        local pos
        if state.is_rendering_to_ui then
            local dt_beats = state.block_size / state.samplerate * state.tempo / 60
            state.ui_pos = (state.ui_pos or 0) + dt_beats
            pos = state.ui_pos
        else
            pos = state.songpos
        end

        local fsp = math.floor(pos)
        clock:tick(fsp, pos - fsp)
    end

    -- Retrigger envelopes if enabled in config
    if clock.newbeat and state.retrigger_envelopes then
        state.retrigger_AEG = true
        state.retrigger_FEG = true
    end

    -- Cyclic generator: scale by step, wrap by length, then wrap onto pitches
    local position = state.clock.intphase % length
    local index = (step * (position + offset)) % length
    local res = state.pitches[(index % #state.pitches) + 1]

    -- Output
    state.output = res

    -- LFO display scaling
    if state.is_rendering_to_ui then
        state.output = res / math.max_abs(state.pitches)
    end

    return state
end