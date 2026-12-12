-- This formula keytracks over a given range.
-- It will stay at -1 below the startkey, output 1 at the endkey, and increase linearly between them.

function init(state)
    state.startkey = math.floor(state.startphase * 127 + 0.5)
    state.endkey = math.floor((state.deform * 0.5 + 0.5) * 127 + 0.5)

    -- a breakpoint needs at least one key of room on either side
    state.startkey = math.min(state.startkey, 125)
    state.endkey = math.min(math.max(state.endkey, state.startkey + 2), 127)

    -- zero crossing, placed proportionally inside the min..max span
    local span = state.endkey - state.startkey

    state.breakkey = state.startkey + math.floor(span * abs(state.amplitude) + 0.5)
    state.breakkey = math.min(math.max(state.breakkey, state.startkey + 1), state.endkey - 1)

    state.lo_inv = 1.0 / (state.breakkey - state.startkey)
    state.hi_inv = 1.0 / (state.endkey - state.breakkey)

    state.labels =
    {
        phase     = "Min Key: "   .. state.startkey,
        deform    = "Max Key: "   .. state.endkey,
        amplitude = "Breakpoint: " .. state.breakkey,
    }

    state.use_rate      = false
    state.use_envelope  = false
    state.use_amplitude = false

    if state.is_rendering_to_ui then
        state.sec_per_block   = state.block_size / state.samplerate
        state.lfo_display_sec = 5.5
        state.graph_sec       = 0
    end

    return state
end

local function keytrack(state, key)
    if key <= state.startkey then
        return -1
    elseif key >= state.endkey then
        return 1
    elseif key < state.breakkey then
        return (key - state.breakkey) * state.lo_inv   -- -1 .. 0
    else
        return (key - state.breakkey) * state.hi_inv   --  0 .. 1
    end
end

function process(state)
    local key

    if state.is_rendering_to_ui then
        -- sweep a virtual key across the full MIDI range over the display width
        state.graph_sec = state.graph_sec + state.sec_per_block

        local t = state.graph_sec / state.lfo_display_sec

        if t > 1 then
            t = 1
        end

        key = t * 127
    else
        key = state.key
    end

    state.output = keytrack(state, key)

    return state
end