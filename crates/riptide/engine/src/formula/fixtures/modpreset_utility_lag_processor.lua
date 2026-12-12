--[[
    Lag Processor

    Smooths an input signal using a one-pole exponential lag filter, with separate rise and fall times.

    To use, modulate the Input slider with the signal to smooth.
]]

function init(state)
    -- Config
    state.min_sec = 0.01 -- Fastest time
    state.max_sec = 4 -- Slowest time

    -- LFO display
    if state.is_rendering_to_ui then
        state.lfo_display_sec = 5.5
        state.graph_sec = 0
    end

    -- Filter time constants
    state.tau_min = state.min_sec / 3
    state.tau_max = state.max_sec / 3

    -- Labels: the displayed time is ~3τ, where the move reads as 95% complete
    local rise = state.min_sec * (state.max_sec / state.min_sec) ^ state.startphase
    local fall = state.min_sec * (state.max_sec / state.min_sec) ^ ((state.deform + 1) * 0.5)

    local function fmt(s)
        if s < 1 then
            return string.format("%d ms", s * 1000 + 0.5)
        else
            return string.format("%.2f s", s)
        end
    end
    state.labels = { phase = "Rise: " .. fmt(rise), deform = "Fall: " .. fmt(fall), amplitude = "Input" }

    -- Setup
    state.sec_per_block = state.block_size / state.samplerate
    state.lagprior = 0

    state.clamp_output = false
    state.use_amplitude = false -- Amplitude slider is the input signal, not an output gain
    state.use_envelope = false
    state.use_rate = false

    return state
end

function process(state)
    -- LFO display: start at 0 (~3px), step up to 1, then back to 0 at the midpoint
    local input
    if state.is_rendering_to_ui then
        state.graph_sec = state.graph_sec + state.sec_per_block
        if state.graph_sec < state.lfo_display_sec * 0.01 then
            input = 0
        elseif state.graph_sec < state.lfo_display_sec * 0.5 then
            input = 1
        else
            input = 0
        end
    else
        input = state.amplitude
    end

    local rise = state.startphase
    local fall = (state.deform + 1) * 0.5
    local delta = input - state.lagprior
    local time = (delta >= 0) and rise or fall
    local sec = state.tau_min * (state.tau_max / state.tau_min) ^ time

    -- One-pole filter: coeff is the fraction of the gap closed each block, per direction
    local coeff = 1 - math.exp(-state.sec_per_block / sec)
    state.lagprior = state.lagprior + delta * coeff

    state.output = state.lagprior

    return state
end