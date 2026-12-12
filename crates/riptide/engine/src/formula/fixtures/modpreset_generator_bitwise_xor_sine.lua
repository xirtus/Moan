--[[
    Bitwise XOR Sine

    Quantizes and bitwise XORs together two sines.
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

    local sin_a = math.sin(2 * math.pi * ((state.a_phase + state.startphase) % 1))
    local sin_b = math.sin(2 * math.pi * state.b_phase)

    local a = math.min(scale - 1, math.floor((sin_a * 0.5 + 0.5) * scale))
    local b = math.min(scale - 1, math.floor((sin_b * 0.5 + 0.5) * scale))
    local xor = bit.bxor(a, b)

    state.output = (xor / (scale * 0.5)) - 1

    return state
end