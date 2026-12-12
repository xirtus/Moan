--[[
    Bitwise XOR Phasor

    Quantizes and bitwise XORs together two phasors.
]]

function init(state)
    -- Setup
    state.a_phase = 0
    state.b_phase = 0

    state.labels = { deform = "Ratio", amplitude = "Bit Depth" }
    state.use_amplitude = false

    return state
end

function process(state)
    local mod_ratio = state.deform * 2
    local bits = math.floor(abs(state.amplitude) * 7) + 1
    local scale = 2 ^ bits

    local rate_hz = 2 ^ state.rate
    local dt = state.block_size / state.samplerate * rate_hz

    state.a_phase = (state.a_phase + dt) % 1
    state.b_phase = (state.b_phase + dt * mod_ratio) % 1

    local a = math.floor((state.a_phase + state.startphase) % 1 * scale)
    local b = math.floor(state.b_phase * scale)
    local xor = bit.bxor(a, b)

    state.output = (xor / (scale * 0.5)) - 1

    return state
end