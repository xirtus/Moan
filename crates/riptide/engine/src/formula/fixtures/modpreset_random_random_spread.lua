--[[
    Random Spread

    Generates and holds a random value per voice and per output, assigned to voices in round robin fashion.
    The table persists until the mode or polyphony changes.

    Modes:
        1: Uniform distribution (-1 to 1)
        2: Normal/Gaussian distribution (centered on 0)
]]

function init(state)
    -- Config
    local positions = state.poly_limit -- Use state.poly_limit for polyphony limit or any other integer
    local sigma = 1 / 3 -- Normal distribtution only, with σ=1/3 ~99% fall within +1/-1
    local limit = true -- Limits normal distribition output to within -1 and 1 if set true

    -- Setup
    local mode_names = { "Uniform", "Normal" }
    local mode_count = #mode_names
    local mode = math.min(math.floor(state.startphase * mode_count) + 1, mode_count)
    local outputs = 16 -- Number of independent output values

    local function random_value()
        if mode == 1 then  -- Uniform
            return math.random() * 2 - 1
        elseif mode == 2 then -- Normal
            local res = math.random_normal(0, sigma)
            return limit and math.clamp(res, -1, 1) or res
        end
    end

    -- Shared table namespace
    shared[state.lfo_id] = shared[state.lfo_id] or {}

    local ns = shared[state.lfo_id]

    if not ns.random_spread or #ns.random_spread ~= positions or ns.mode ~= mode then
        ns.random_spread = {}
        ns.mode = mode

        -- Fill the spread table with a random value for each position and output
        for i = 1, positions do
            local row = {}
            for o = 1, outputs do row[o] = random_value() end
            ns.random_spread[i] = row
        end
    end

    -- Output
    local index = (state.voice_id % positions) + 1
    state.output = ns.random_spread[index]

    state.labels = { phase = "Mode: " .. mode_names[mode] }
    state.use_rate = false

    return state
end

function process(state)
    return state
end