--[[
    Voice Spread

    Gives each voice its own fixed modulation value, assigned in the order voices arrive
    and held for the voice's entire lifetime.
]]

function init(state)
    -- Config
    local positions = state.poly_limit -- Polyphony Limit or any other integer value

    -- Controls
    positions = math.min(math.floor(state.startphase * math.max(positions - 1, 1)) + 2, positions)
    local mode_count = 4
    local mode = math.min(math.floor((state.deform + 1) * 0.5 * mode_count) + 1, mode_count)

    local slot = state.voice_id % positions

    -- Map a voice slot to its spread value
    local function spread_value(slot, n, mode)
        local max_step = math.max(1, math.ceil(n / 2))
        local sign = (slot % 2 == 0) and -1 or 1

        if mode == 1 then -- Alternate
            return sign * (math.floor(slot / 2) + 1) / max_step
        elseif mode == 2 then -- Converge
            return sign * (max_step - math.floor(slot / 2)) / max_step
        elseif mode == 4 then
            slot = n - 1 - slot
        end

        return slot / (math.max(1, n - 1) * 0.5) - 1
    end

    -- LFO display
    if state.is_rendering_to_ui then
        state.spread_value = spread_value
        state.mode = mode
        state.positions = positions
        state.sec_per_block = state.block_size / state.samplerate
        state.lfo_display_sec = 5.5
        state.graph_sec = 0
    end

    -- Setup
    state.use_rate = false

    -- Labels
    local mode_names = { "Alternate", "Converge", "Ramp Up", "Ramp Down" }
    state.labels = {
        phase = "Positions: " .. positions,
        deform = "Mode: " .. mode_names[mode]
    }

    -- Output
    state.output = spread_value(slot, positions, mode)

    return state
end

function process(state)
    -- LFO display
    if state.is_rendering_to_ui then
        state.graph_sec = state.graph_sec + state.sec_per_block
        local t = state.graph_sec / state.lfo_display_sec -- 0..1
        local n = state.positions
        local slot = math.floor(t * n)
        if slot > n - 1 then slot = n - 1 end

        state.output = state.spread_value(slot, n, state.mode)
    end

    return state
end