--[[
    Random Values

    Generates a new random value for each output on every note on.
]]

function init(state)
    -- Config
    local sigma = 1 / 3 -- Normal distribution only, with σ=1/3 ~99% fall within +1/-1
    local limit = false -- Limits normal distribution output to within -1 and 1 if set true

    -- Setup
    local mode_names = { "Uniform", "Normal" }
    local mode_count = #mode_names
    local mode = math.min(math.floor(state.startphase * mode_count) + 1, mode_count)
    local outputs = 16 -- Number of independent output values

    local function random_value()
        if mode == 1 then -- Uniform
            return math.random() * 2 - 1
        elseif mode == 2 then -- Normal
            local v = math.random_normal(0, sigma)
            return limit and math.clamp(v, -1, 1) or v
        end
    end

    -- Output
    local out = {}
    for i = 1, outputs do out[i] = random_value() end
    state.output = out

    state.labels = { phase = "Mode: " .. mode_names[mode] }
    state.use_rate = false

    return state
end

function process(state)
    return state
end