-- See Tutorial 13 for more info!

function init(state)
    state.LowVoice = surge.mod.Slew:new{ samplerate = state.samplerate,
                                         block_size = state.block_size }
    state.HighVoice = surge.mod.Slew:new{ samplerate = state.samplerate,
                                         block_size = state.block_size }

    state.use_envelope = false

    state.clamp_output = false

    return state
end

function process(state)
    local low_rate = state.macros[1]
    local high_rate = state.macros[2]

    local low_in = state.sustain
    local high_in = state.release

    process = {}
    process[1] = state.LowVoice:run(low_in, low_rate)
    process[2] = state.HighVoice:run(high_in, high_rate)

    state.output = process

    return state
end