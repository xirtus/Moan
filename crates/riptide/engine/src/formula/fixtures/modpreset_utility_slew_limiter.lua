--[[
    Slew Limiter

    Limits how fast a signal can change, adapted from tutorial 12.

    To use, modulate the Input slider with the signal to slew limit.
]]

function init(state)
    -- Config
    state.minsec = 0.01 -- Fastest time
    state.maxsec = 4 -- Slowest time

    -- Setup
    state.block_per_sec = 1 / (state.block_size / state.samplerate)
    state.slewprior = 0

    -- LFO display
    if state.is_rendering_to_ui then
        state.sec_per_block = state.block_size / state.samplerate
        state.lfo_display_sec = 5.5
        state.graph_sec = 0
    end

    -- Labels
    local rise = state.minsec + (state.maxsec - state.minsec) * state.startphase
    local fall = state.minsec + (state.maxsec - state.minsec) * ((state.deform + 1) * 0.5)

    local function fmt(s)
        if s < 1 then
            return string.format("%d ms", s * 1000 + 0.5)
        else
            return string.format("%.2f s", s)
        end
    end
    state.labels = { phase = "Rise: " .. fmt(rise), deform = "Fall: " .. fmt(fall), amplitude = "Input" }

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

    -- What we are solving for here is: if we start at 0 and aim for 1,
    -- we want the number of seconds to reach 1 to be controled by the macro.
    -- Let's assume with the slider at 0% it takes 0.01 second,
    -- and with the slider at 100% it takes 1 seconds
    -- How many cycles will it take? Well:
    local minsec = state.minsec
    local maxsec = state.maxsec
    local maxmin = maxsec - minsec
    local second1 = minsec + maxmin * rise
    local second2 = minsec + maxmin * fall

    -- Convert seconds to blocks by seconds / samplerate * blocksize
    local block1 = second1 * state.block_per_sec
    local block2 = second2 * state.block_per_sec

    -- Then the maximum we let it do is the amount it calibrated by a move from 0 to 1
    local maxUp = 1.0 / block1
    local maxDn = 1.0 / block2

    local delta = input - state.slewprior

    if (delta > maxUp) then
        delta = maxUp
    end

    if (delta < -maxDn) then
        delta = -maxDn
    end

    state.slewprior = state.slewprior + delta
    state.output = state.slewprior

    return state
end