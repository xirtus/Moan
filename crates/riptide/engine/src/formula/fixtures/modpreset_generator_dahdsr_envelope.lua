--[[
    DAHDSR Envelope

    A clock-synced envelope generator. Each trigger runs Delay, Attack and
    Decay down to the sustain level, holds there until the gate closes, then
    releases from whatever level it had reached rather than from sustain.

    In Clocked Loop mode the envelope retriggers on every clock step and Hold
    sets the gate length, capped at one step so the release always has room to
    run. In One-shot mode it triggers at note-on, the gate stays open until
    note-off, and Hold is unused. For a hold-at-peak stage, set Sustain to 1.
--]]

function init(state)
    -- Config
    state.clockmode = 2 -- Use the LFO rate as the clock (1) or the DAW/host song position otherwise

    -- Shared table namespace
    shared[state.lfo_id] = shared[state.lfo_id] or {}
    local ns = shared[state.lfo_id]

    -- Setup shared data
    if not ns.init then
        ns.init = true
        ns.LOG_4_3 = math.log(4 / 3, 2)
        ns.LOG_3_2 = math.log(3 / 2, 2)

        ns.mode_names = { "Clocked Loop", "One-Shot" }
        ns.mode_count = #ns.mode_names
        ns.shape_names = { "Linear", "Quadratic", "Quartic", "Exponential", "Logarithmic", "S-Curve" }
        ns.shape_count = #ns.shape_names

        -- Rate slider to clock numerator/denominator
        function ns:rate_to_clock(rate)
            local i = math.floor(rate)
            local f = rate - i
            local exp, n, d = i, 1, 1

            if math.abs(f - self.LOG_4_3) < 1e-4 then
                n, d, exp = 1, 3, exp + 2
            elseif math.abs(f - self.LOG_3_2) < 1e-4 then
                n, d, exp = 3, 1, exp - 1
            end

            if exp >= 0 then
                return n * 2 ^ exp, d
            else
                return n, d * 2 ^ -exp
            end
        end

        -- Convert a 0..1 envelope-time slider to a duration in beats
        function ns:slider_to_beats(v, tempo)
            local f = -8 + 13 * v
            return 2 ^ (f + 1) -- 1 whole note = 4 beats
        end

        -- Shape a normalized 0..1 ramp
        function ns:curve(x, shape)
            if x <= 0 then return 0 end
            if x >= 1 then return 1 end
            if shape == 2 then
                return x * x
            elseif shape == 3 then
                return x * x * x * x
            elseif shape == 4 then
                return (math.exp(x) - 1) / (math.exp(1) - 1)
            elseif shape == 5 then
                return math.log(x * (math.exp(1) - 1) + 1)
            elseif shape == 6 then
                return x * x * (3 - 2 * x)
            end
            return x
        end

        -- Delay at 0, Attack 0->1, Decay 1->sustain, then hold at sustain
        -- t is elapsed beats since the trigger
        function ns:env_level(t, dl, a, d, s, shape)
            if t < dl then return 0 end
            t = t - dl
            if t < a then return (a > 0) and self:curve(t / a, shape) or 1 end
            t = t - a
            if t < d then
                if d <= 0 then return s end
                return s + (1 - s) * self:curve(1 - t / d, shape)
            end
            return s
        end

        -- (Re)start the envelope, gate_len of nil holds the gate open until note-off, which is what one-shot mode wants
        function ns:trigger(state, gate_len)
            state.env_t = 0
            state.triggered = true
            state.gate_len = gate_len
            state.rel_t0 = nil
            state.rel_level = 0
        end
    end

    -- LFO display
    if state.is_rendering_to_ui then
        state.sec_per_block = state.block_size / state.samplerate
        state.lfo_display_sec = 5.5
        state.graph_sec = 0
    end

    -- Labels
    local mode = math.min(math.floor(state.startphase * ns.mode_count) + 1, ns.mode_count)
    local shape = math.min(math.floor((state.deform + 1) * 0.5 * ns.shape_count) + 1, ns.shape_count)

    state.labels = {
        phase = "Mode: " .. ns.mode_names[mode],
        deform = "Shape: " .. ns.shape_names[shape]
    }

    -- Initialize state variables
    state.clock = surge.mod.ClockDivider:new{ numerator = 1, denominator = 1 }

    state.osc_int, state.osc_frac = 0, 0
    state.ui_pos = 0       -- display-only song position, in beats
    state.env_t = 0        -- elapsed beats since the last trigger
    state.triggered = false
    state.gate_len = nil   -- gate length in beats, nil while the gate is held open
    state.rel_t0 = nil     -- env_t at which the release began
    state.rel_level = 0    -- level the release started from
    state.skip_first = true -- Skip first (partial) beat in clockmode 2

    state.clamp_output = false
    state.use_envelope = false
    state.use_rate = false

    return state
end

function process(state)
    -- Shared table namespace
    shared[state.lfo_id] = shared[state.lfo_id] or {}
    local ns = shared[state.lfo_id]

    local tempo = state.tempo
    local ui = state.is_rendering_to_ui

    -- Controls
    local mode_count = 2
    local mode = math.min(math.floor(state.startphase * mode_count) + 1, mode_count)

    local shape_count = 6
    local shape = math.min(math.floor((state.deform + 1) * 0.5 * shape_count) + 1, shape_count)

    -- The display simulates a note-off partway through the window. In loop mode
    -- that stops the clock retriggering and leaves the graph flat, so ignore it
    -- and draw a held note. One-shot wants it: it's what ends the single cycle
    -- and draws the release stage.
    local released = state.released and (not ui or mode == 2)

    -- Stage times in beats
    local dl = ns:slider_to_beats(state.delay, tempo)
    local a = ns:slider_to_beats(state.attack, tempo)
    local h = ns:slider_to_beats(state.hold, tempo) -- gate length, not a stage
    local d = ns:slider_to_beats(state.decay, tempo)
    local r = ns:slider_to_beats(state.release, tempo)
    local s = math.clamp(state.sustain, 0, 1)

    -- Internal oscillator, one cycle per step
    if not state.dt or state.last_rate ~= state.rate then
        state.last_rate = state.rate
        state.dt_sec = state.block_size / state.samplerate
        state.dt = state.dt_sec * (2 ^ state.rate)
    end

    state.osc_frac = state.osc_frac + state.dt
    while state.osc_frac >= 1 do
        state.osc_frac = state.osc_frac - 1
        state.osc_int = state.osc_int + 1
    end

    -- Elapsed time is accumulated per call
    local dt_beats = state.dt_sec * tempo / 60
    state.env_t = state.env_t + dt_beats

    -- Update ClockDivider with the current cycle and phase depending on clockmode
    local clock = state.clock
    local step_beats
    if state.clockmode == 1 then
        clock:tick(state.osc_int, state.osc_frac)
        step_beats = (2 ^ -state.rate) * tempo / 60
    else
        if state.last_clock_rate ~= state.rate then
            state.last_clock_rate = state.rate
            clock.numerator, clock.denominator = ns:rate_to_clock(state.rate)
        end
        local pos
        if ui then
            state.ui_pos = state.ui_pos + dt_beats
            pos = state.ui_pos
        else
            pos = state.songpos
        end
        local fsp = math.floor(pos)
        clock:tick(fsp, pos - fsp)
        step_beats = clock.denominator / clock.numerator
    end

    -- Hold sets the gate length, capped at one step so the release always has room to run before the next trigger.
    -- One-shot holds the gate open instead
    local gate_len = (mode == 1) and math.min(h, step_beats) or nil

    -- Note-on: one-shot has no clock to start it. Loop mode waits for a newbeat
    if not state.triggered and not released then
        if mode == 2 or state.clockmode == 1 then
            ns:trigger(state, gate_len)
        end
    end

    -- Loop mode retriggers on every clock step
    -- In clockmode 2 the first newbeat is the divider's initial tick rather than a grid crossing, so skip it
    if mode == 1 and clock.newbeat and not released then
        if state.skip_first and state.clockmode ~= 1 then
            state.skip_first = false
        else
            ns:trigger(state, gate_len)
        end
    end

    -- The release starts when the gate closes: at the end of the gate window in
    -- loop mode, or at note-off in one-shot mode then ramps down from whatever
    -- level the envelope had reached rather than from sustain
    if not state.rel_t0 then
        local t0
        if released then
            t0 = state.env_t
        elseif state.gate_len and state.env_t >= state.gate_len then
            t0 = state.gate_len
        end
        if t0 then
            state.rel_t0 = t0
            state.rel_level = ns:env_level(t0, dl, a, d, s, shape)
        end
    end

    -- Level for this block
    local level = 0
    if state.triggered then
        if state.rel_t0 then
            if r > 0 then
                level = state.rel_level * ns:curve(1 - (state.env_t - state.rel_t0) / r, shape)
            end
        else
            level = ns:env_level(state.env_t, dl, a, d, s, shape)
        end
    end

    -- Output
    state.output = level

    return state
end