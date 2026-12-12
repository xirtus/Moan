function init(state)
    state.rho = 28
    state.sigma = 10
    state.beta = 7 / 3
    state.dt = 0.00065
    state.state = { 1, 1, 1 }

    return state
end

function process(state)
    local s = state.state
    local x, y, z = s[1], s[2], s[3]
    local sigma, rho, beta = state.sigma, state.rho, state.beta
    local total = state.dt * (2 ^ state.rate)

    -- Split into steps no larger than the stability limit
    local max_dt = 0.004
    local steps = math.max(1, math.ceil(total / max_dt))
    local dt = total / steps

    local dx, dy, dz
    for _ = 1, steps do
        dx = sigma * (y - x)
        dy = x * (rho - z) - y
        dz = x * y - beta * z
        x = x + dx * dt
        y = y + dy * dt
        z = z + dz * dt
    end

    -- NaN guard
    if x ~= x or math.abs(x) > 1e6 then
        x, y, z = 1, 1, 1
    end

    local d = state.deform
    local ax = 1 - ( d < 0 and -d or d )
    local ay = d > 0 and d or 0
    local az = d < 0 and -d or 0

    state.output = ( ax * x + ay * y + az * (z - 20) ) * 0.05
    state.state = { x, y, z }
    state.deltas = { dx, dy, dz }

    return state
end