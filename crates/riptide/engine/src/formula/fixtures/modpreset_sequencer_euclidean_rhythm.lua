--[[
    Euclidean Rhythm Sequencer

    Generates a Euclidean rhythm by distributing a chosen number of events
    as evenly as possible across a pattern of fixed length. Events retrigger
    the AEG and FEG envelopes, with an optional sequence table for pitch or
    other modulation.

    https://en.wikipedia.org/wiki/Euclidean_rhythm

    Adapted from Eric Björklund's algorithm proposed in
    "The Theory of Rep-Rate Pattern Generation in the SNS Timing System",
    and described by Godfried Toussaint in
    "The Euclidean Algorithm Generates Traditional Musical Rhythms".
    https://cgm.cs.mcgill.ca/~godfried/publications/banff.pdf
--]]

function init(state)
    -- Config
    state.sequence = { 0, 7, 0, 12 } -- Optional and independent sequence for pitch or other modulation, values in semitones
    state.clockmode = 1 -- Use the LFO rate as the clock (1) or the DAW/host song position otherwise

    -- Shared table namespace
    shared[state.lfo_id] = shared[state.lfo_id] or {}
    local ns = shared[state.lfo_id]

    -- Setup shared data
    if not ns.init then
        ns.init = true

        function ns:euclidean(length, events, offset)
            local remainders, counts, pattern, aligned = {}, {}, {}, {}
            local divisor = length - events
            local level = 1
            offset = offset % length

            table.insert(remainders, events)
            while true do
                table.insert(counts, math.floor(divisor / remainders[level]))
                table.insert(remainders, divisor % remainders[level])
                divisor = remainders[level]
                level = level + 1
                if remainders[level] <= 1 then break end
            end
            table.insert(counts, divisor)

            local function build(l)
                if l == -1 then table.insert(pattern, 0)
                elseif l == -2 then table.insert(pattern, 1)
                else
                    for i = 1, counts[l + 1] do build(l - 1) end
                    if remainders[l + 1] ~= 0 then build(l - 2) end
                end
            end
            build(level - 1)

            -- Find index of first event
            local index = 1
            for i = 1, #pattern do
                if pattern[i] == 1 then index = i break end
            end

            -- Align and offset pattern
            for i = 1, #pattern do
                aligned[i] = pattern[((i + index - offset - 2) % #pattern) + 1]
            end

            return aligned
        end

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
    local length = 2 + math.floor(state.startphase * 14 + 0.5) -- length: 2..16
    local events = 1 + math.floor((state.deform + 1) * 0.5 * (length - 2) + 0.5) -- events: 1..length-1
    local offset = math.floor(state.amplitude * length + 0.5) % length -- offset: 0..length-1
    state.labels = { phase = "Length: " .. length, deform = "Events: " .. events, amplitude = "Offset: " .. offset }

    -- Initialize state variables
    state.pattern = {}
    state.length, state.events, state.offset = -1, -1, -1 -- Force a rebuild on first call
    state.osc_int, state.osc_frac = 0, 0
    state.trig_step, state.pitch_step = 1, 1
    state.clock = surge.mod.ClockDivider:new{ numerator = 1, denominator = 1 }

    state.clamp_output = false
    state.use_amplitude = false

    return state
end

function process(state)
    -- Controls
    local length = 2 + math.floor(state.startphase * 14 + 0.5) -- length: 2..16
    local events = 1 + math.floor((state.deform + 1) * 0.5 * (length - 2) + 0.5) -- events: 1..length-1
    local offset = math.floor(state.amplitude * length + 0.5) % length -- offset: 0..length-1

    local ui = state.is_rendering_to_ui
    local clock = state.clock

    -- Shared table namespace
    shared[state.lfo_id] = shared[state.lfo_id] or {}
    local ns = shared[state.lfo_id]

    -- Rebuild the pattern when length, events or offset changes
    if length ~= state.length or events ~= state.events or offset ~= state.offset then
        state.length, state.events, state.offset = length, events, offset
        state.pattern = ns:euclidean(length, events, offset)
        if state.trig_step > #state.pattern then state.trig_step = 1 end
    end

    -- Update ClockDivider with the current cycle and phase depending on clockmode
    if state.clockmode == 1 or ui then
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

        local fsp = math.floor(state.songpos)
        clock:tick(fsp, state.songpos - fsp)
    end

    -- LFO display
    if ui then
        local step = state.osc_int % #state.pattern
        state.output = state.pattern[step + 1] -- 0 or 1
        return state
    end

    if clock.newbeat then
        -- Retrigger the envelopes if there is an event at the current step
        if state.pattern[state.trig_step] == 1 then
            state.retrigger_AEG = true
            state.retrigger_FEG = true
        end

        -- Set output from sequence
        state.output = state.sequence[state.pitch_step]

        -- Advance and wrap step counters
        state.trig_step, state.pitch_step = state.trig_step + 1, state.pitch_step + 1
        if state.trig_step > #state.pattern then state.trig_step = 1 end
        if state.pitch_step > #state.sequence then state.pitch_step = 1 end
    end

    return state
end