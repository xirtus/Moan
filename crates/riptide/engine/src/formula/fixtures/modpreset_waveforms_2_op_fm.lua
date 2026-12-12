--[[
    Two-Op FM

    Two-operator Frequency Modulation LFO.
]]

function init(state)
    -- Setup
    state.mod_phase = 0
    state.carrier_phase = 0

    state.labels = { rate = "Carrier", deform = "Ratio", amplitude = "FM Depth"}
    state.use_amplitude = false

    return state
end

function process(state)
    local mod_ratio = 1 + (state.deform + 1) * 2.5 -- modulator ratio 1..6x
    local mod_index = state.amplitude * 5 -- modulation depth 0..5

    local rate_hz = 2 ^ state.rate
    local dt = state.block_size / state.samplerate * rate_hz

    state.mod_phase = (state.mod_phase + dt * mod_ratio) % 1
    state.carrier_phase = (state.carrier_phase + dt) % 1

    local modulator = mod_index * math.sin(2 * math.pi * state.mod_phase)
    local carrier = math.sin(2 * math.pi * (state.carrier_phase + state.startphase) + modulator)

    state.output = carrier

    return state
end