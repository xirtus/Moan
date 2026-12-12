--[[
    Mandelbrot Orbit

    Adapted from FractalSoundExplorer by HackerPoet
    https://github.com/HackerPoet/FractalSoundExplorer

    Iterates the Mandelbrot equation z = z² + c and outputs the direction
    and position of the resulting orbit. The Real and Imaginary sliders
    select the point being explored in the complex plane.

    Outputs
        [1] Orbit vector x
        [2] Orbit vector y
        [3] Interpolated orbit x position
        [4] Interpolated orbit y position
]]

function init(state)
    -- Config
    state.escape_radius = 1000
    state.graph_output = 1 -- Select output to graph in the LFO display

    -- Setup
    state.escape = state.escape_radius * state.escape_radius
    state.t = 0

    -- Orbit position z, seeded to c (z0 = c)
    state.x = (state.startphase * 3.5) - 2.5 -- real axis [-2.5 .. 1.0]
    state.y = ((state.deform + 1) * 0.5) * 3 - 1.5 -- imaginary axis [-1.5 .. 1.5]

    -- Previous orbit position, for interpolation
    state.px = state.x
    state.py = state.y

    state.labels = { phase = "Real Axis", deform = "Imaginary Axis" }

    return state
end

function process(state)
    -- Controls
    local cx = (state.startphase * 3.5) - 2.5 -- real axis -2.5..1.0
    local cy = ((state.deform + 1) * 0.5) * 3 - 1.5 -- imaginary axis -1.5..1.5
    local rate_hz = 2 ^ state.rate

    local dt = state.block_size / state.samplerate * rate_hz

    -- Advance phase, iterate orbit when t crosses 1
    state.t = state.t + dt
    while state.t >= 1 do
        state.t = state.t - 1

        local x, y = state.x, state.y
        state.px = x
        state.py = y

        -- z = z^2 + c
        local nx = x * x - y * y + cx
        local ny = 2 * x * y + cy
        state.x = nx
        state.y = ny

        -- Reset if escaped
        if nx * nx + ny * ny > state.escape then
            state.x, state.y = cx, cy
        end
    end

    -- Cosine interpolation between previous and current orbit point
    local s = 0.5 - 0.5 * math.cos(state.t * math.pi)

    local xi = s * state.x + (1 - s) * state.px
    local yi = s * state.y + (1 - s) * state.py

    -- Normalized displacement of current point relative to c
    local dx = state.x - cx
    local dy = state.y - cy
    local dmag = 1 / math.sqrt(1e-12 + dx * dx + dy * dy)

    local pdx = state.px - cx
    local pdy = state.py - cy
    local pdmag = 1 / math.sqrt(1e-12 + pdx * pdx + pdy * pdy)

    -- Interpolate the normalized displacement
    local idx = s * (dx * dmag) + (1 - s) * (pdx * pdmag)
    local idy = s * (dy * dmag) + (1 - s) * (pdy * pdmag)

    state.output = {
        idx, -- [1] Orbit vector x
        idy, -- [2] Orbit vector y
        math.tanh(xi), -- [3] Interpolated orbit x position, soft clipped
        math.tanh(yi) -- [4] Interpolated orbit y position, soft clipped
    }

    -- LFO display
    if state.is_rendering_to_ui then
        state.output[1] = state.output[state.graph_output]
    end

    return state
end