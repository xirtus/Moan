--[[
    Turing machine sequence looper

    Sequence Stability slider:
        0%   = new random value every step
        50%  = each step has 50% chance of being replaced
        100% = sequence loops perfectly
]]

function init(state)
    --- Config ---
    state.quantize            = true
    state.retrigger_envelopes = true
    state.hold_on_release     = false -- once a key is released, holds last value instead of continuing playback

    state.quantize_step = 12
    state.loop_size     = 8

    state.seed = 42
    -- state.seed = state.voice_id -- Uncomment to give each voice a unique sequence

    state.last_value = 0

    --- Formula params ---
    state.clamp_output = true
    state.labels = { deform = "Sequence Stability" }

    return state
end

function process(state)
    local lock = abs(state.deform)
    local step = (state.intphase % state.loop_size) + 1

    if state.hold_on_release and state.released and not state.is_rendering_to_ui then
        state.output = state.last_value
        return state
    end

    -- Seed RNG once
    if not state.seeded then
        math.randomseed(state.seed)
        state.seeded = true
    end

    -- Initialize sequence buffer
    if state.buffer == nil then
        state.buffer = {}

        for i = 1, state.loop_size do
            state.buffer[i] = math.random() * 2 - 1
        end
    end

    -- Clock: advance when intphase increments
    if state.intphase ~= state.prev_intphase then
        state.prev_intphase = state.intphase
        if state.retrigger_envelopes then
            state.retrigger_AEG = true
            state.retrigger_FEG = true
        end

        if math.random() >= lock then
            state.buffer[step] = math.random() * 2 - 1
        end
    end

    -- Output
    local val = state.buffer[step]

    if state.quantize then
        val = math.floor(val * state.quantize_step + 0.5)
        state.output = val / state.quantize_step
    else
        state.output = val
    end

    state.last_value = state.output

    return state
end