--[[
    Level Quantizer

    Rounds the input signal to the nearest of N evenly spaced output levels between 0 and 1, or -1 and 0.
    To use, modulate the Input Level (Amplitude) slider with the modulator you want to quantize.

    Input
        Amplitude slider: Signal to quantize
]]

function init(state)
    -- Config
    state.max_steps = 99 -- it's 100 actually, see the calculation below

    -- Setup
    state.use_amplitude = false
    state.use_envelope  = false
    state.use_rate      = false

    -- LFO display
    if state.is_rendering_to_ui then
        state.sec_per_block = state.block_size / state.samplerate
        state.lfo_display_sec = 5.5
        state.graph_sec = 0
    end

    state.steps = math.max(1, math.floor(state.startphase * state.max_steps + 0.5) + 1)

    state.labels = { phase = "Steps: " .. state.steps, deform = "Rounding Bias", amplitude = "Input" }

    return state
end

function process(state)
    local input

    -- LFO display: sweep across the input range to draw the staircase
    if state.is_rendering_to_ui then
        state.graph_sec = state.graph_sec + state.sec_per_block
        input = state.graph_sec / state.lfo_display_sec
    else
        input = state.amplitude
    end

    state.output = math.floor(input * state.steps + (0.5 - state.deform * 0.5)) / state.steps

    return state
end