--[[
    Lorenz Attractor (RK4)

    Runge–Kutta integration version.
]]

function init(state)
    -- Setup
    state.x = 1
    state.y = 1
    state.z = 1

    state.labels = { phase = "Rho", deform="Sigma", amplitude="Beta"}
    state.use_amplitude = false

    return state
end

function process(state)
    local rate_hz = 2 ^ state.rate
    local dt = state.block_size / state.samplerate * rate_hz

    local rho = 7 + state.startphase * (49 - 7) -- 28 at center slider position
    local sigma = 5 + ((state.deform + 1) / 2) * (15 - 5) -- 10 at center
    local beta  = 4 / 3 + ((state.amplitude + 1) / 2) * (8 / 3) -- 8/3 at center

    local function deriv(s, sigma, rho, beta)
        local x, y, z = s[1], s[2], s[3]
        return {
            sigma * (y - x),
            x * (rho - z) - y,
            x * y - beta * z
        }
    end

    local s0 = { state.x, state.y, state.z }
    local k1 = deriv(s0, sigma, rho, beta)
    local s1 = { s0[1] + 0.5 * dt * k1[1], s0[2] + 0.5 * dt*k1[2], s0[3] + 0.5 * dt * k1[3] }
    local k2 = deriv(s1, sigma, rho, beta)
    local s2 = { s0[1] + 0.5 * dt * k2[1], s0[2] + 0.5 * dt * k2[2], s0[3] + 0.5 * dt * k2[3] }
    local k3 = deriv(s2, sigma, rho, beta)
    local s3 = { s0[1] + dt * k3[1], s0[2] + dt * k3[2], s0[3] + dt * k3[3] }
    local k4 = deriv(s3, sigma, rho, beta)

    state.x = s0[1] + dt / 6 * (k1[1] + 2 * k2[1] + 2 * k3[1] + k4[1])
    state.y = s0[2] + dt / 6 * (k1[2] + 2 * k2[2] + 2 * k3[2] + k4[2])
    state.z = s0[3] + dt / 6 * (k1[3] + 2 * k2[3] + 2 * k3[3] + k4[3])

    -- NaN guard
    if math.abs(state.x) > 1e10 or math.abs(state.y) > 1e10 or math.abs(state.z) > 1e10 then
        state.x = 1
        state.y = 1
        state.z = 1
    end

    -- Output
    state.output = (state.x * 0.5 + state.y * 0.5) * 0.05

    return state
end