--[[
    Velocity Curve

    Shapes note velocity through a transfer function.

    Modes
        "off":     Passthrough, output = velocity
        "log":     Rises quickly then smooth
        "exp":     Rises slowly then steep
        "scurve":  S-curve, compressed at both ends, sensitive in the middle
        "invert":  Flipped, high velocity gives low output
]]

function init(state)
    -- Setup
    function state:curve(v, mode, amount)
        local k = 1 + amount * 4
        local res
        if mode == 1 then -- off
            res = v
        elseif mode == 2 then -- exp
            res = v ^ k
        elseif mode == 3 then -- log
            res = v ^ (1 / k)
        elseif mode == 4 then -- s-curve
            local s = v * v * (3 - 2 * v)
            res = v + (s - v) * amount
        else -- "inverse"
            res = 1 - v
        end
        return math.clamp(res, 0, 1)
    end

    -- LFO display
    if state.is_rendering_to_ui then
        state.sec_per_block = state.block_size / state.samplerate
        state.lfo_display_sec = 5.5
        state.graph_sec = 0
    end

    -- Labels
    local mode_names = { "Off", "Logarithmic", "Exponential", "S-Curve", "Invert" }
    state.mode_count = #mode_names
    local mode = math.min(math.floor(state.startphase * state.mode_count) + 1, state.mode_count)
    state.labels = { phase = "Mode: " .. mode_names[mode], deform = "Curve" }

    state.use_envelope = false
    state.use_rate     = false

    return state
end

function process(state)
    -- Controls
    local mode = math.min(math.floor(state.startphase * state.mode_count) + 1, state.mode_count)
    local amount = (state.deform + 1) * 0.5

    -- LFO display
    local input
    if state.is_rendering_to_ui then
        state.graph_sec = state.graph_sec + state.sec_per_block
        input = state.graph_sec / state.lfo_display_sec
    else
        input = state.velocity / 127 -- MIDI 0..127 -> 0..1
    end

    -- Output
    state.output = state:curve(input, mode, amount)

    return state
end