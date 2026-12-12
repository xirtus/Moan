--[[
    Circular Buffer Delay

    Delays the Amplitude input using a circular buffer with a resolution of one sample block.
    The Delay slider sets the read position in the buffer, while the Mix slider controls
    the amount of delayed signal.

    To use, modulate the Amplitude slider with a signal to delay.
]]

function init(state)
    -- Config
    state.max_delay_ms = 500 -- Maximum delay time in milliseconds

    -- Setup
    local delay_blocks = math.ceil((state.max_delay_ms / 1000) * state.samplerate / state.block_size)
    state.buffer = {}
    state.buffer_length = delay_blocks + 1
    state.write_head = 1

    local bl = state.buffer_length
    state.buffer = math.zeros(bl)

    local del = math.floor(state.startphase * state.max_delay_ms)
    state.labels = { phase = "Delay: " .. del .. " ms", deform = "Mix", amplitude = "Input" }

    state.clamp_output = false
    state.use_amplitude = false
    state.use_rate = false

    return state
end

function process(state)
    local input = state.amplitude
    local bl = state.buffer_length

    -- Write head
    state.buffer[state.write_head] = input
    state.write_head = state.write_head % bl + 1

    -- Read head
    local offset = math.floor(state.startphase * (bl - 1))
    local read_head = (state.write_head - 1 - offset) % bl + 1

    -- Output
    local mix = (state.deform + 1) * 0.5
    local del = state.buffer[read_head]
    state.output = input * (1 - mix) + del * mix

    return state
end