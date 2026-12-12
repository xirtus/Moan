--[[
    Voice Panner

    Assigns each voice a fixed stereo position from a spread table.

    To use, modulate the Scene output's Pan slider with this modulator at +100% depth.
]]

function init(state)
    -- Config
    local pan_positions = {-1, 1, -0.75, 0.75, -0.5, 0.5, -0.25, 0.25}

    -- LFO display
    if state.is_rendering_to_ui then
        state.pan_positions = pan_positions
        state.sec_per_block = state.block_size / state.samplerate
        state.lfo_display_sec = 5.5
        state.graph_sec = 0
    end

    -- Setup
    state.use_rate = false

    -- Output
    local index = (state.voice_id % #pan_positions) + 1
    state.output = pan_positions[index]

    return state
end

function process(state)
    -- LFO display
    if state.is_rendering_to_ui then
        state.graph_sec = state.graph_sec + state.sec_per_block
        local t = state.graph_sec / state.lfo_display_sec -- 0..1
        local n = #state.pan_positions
        local i = math.floor(t * n) + 1
        if i > n then i = n end
        state.output = state.pan_positions[i]
    end
    
    return state
end