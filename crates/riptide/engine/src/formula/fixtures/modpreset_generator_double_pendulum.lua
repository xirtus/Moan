--[[
    Double pendulum motion equations from https://www.myphysicslab.com/pendulum/double-pendulum-en.html
    by Erik Neumann

    Outputs: [1]=x1  [2]=y1  [3]=x2  [4]=y2  [5]=θ1  [6]=θ2  [7]=ω1  [8]=ω2
]]

function init(state)

    --- Config ---
    state.l1 = 1 -- Upper rod length
    state.l2 = 2 -- Lower rod length
    state.m1 = 1 -- Upper mass
    state.m2 = 1 -- Lower mass

    state.g  = 9.8 -- Gravitational constant
    state.b = 0    -- Damping factor

    state.w1 = 2  -- Initial angular velocity of upper rod
    state.w2 = -1 -- Initial angular velocity of lower rod

    state.graph_output = 1 -- Select which output to graph in the LFO display

    state.labels = { phase = "Upper Angle", deform = "Lower Angle" }

    --- Formula params ---
    state.th1 = state.startphase * math.pi * 0.99 -- Initial angle of upper rod
    state.th2 = ((state.deform + 1) / 2) * math.pi * 0.99 -- Initial angle of lower rod

    return state
end

local function deriv(s, g, l1, l2, m1, m2, b)
    local th1, th2, w1, w2 = s[1], s[2], s[3], s[4]
    local d     = th1 - th2
    local denom = 2*m1 + m2 - m2*math.cos(2 * d)
    local dw1 = (
        -g * (2 * m1 + m2) * math.sin(th1)
        - m2 * g * math.sin(th1 - 2 * th2)
        - 2 * math.sin(d) * m2 * (w2 * w2 * l2 + w1 * w1 * l1 * math.cos(d))
    ) / (l1 * denom)
    local dw2 = (
        2 * math.sin(d) * (w1 * w1 * l1 * (m1 + m2)
        + g * (m1 + m2) * math.cos(th1)
        + w2 * w2 * l2 * m2 * math.cos(d)
        )
    ) / (l2 * denom)

    dw1 = dw1 - b * w1
    dw2 = dw2 - b * w2

    return {w1, w2, dw1, dw2}
end

function process(state)
    local rate_norm = ((state.rate + 7) / 16.0) -- -7..9 -> 0..1
    local dt = (rate_norm ^ 2) * 0.02

    local g = state.g
    local b = state.b / 10
    local l1 = state.l1
    local l2 = state.l2
    local m1 = state.m1
    local m2 = state.m2

    local s0 = {state.th1, state.th2, state.w1, state.w2}

    local k1 = deriv(s0, g, l1, l2, m1, m2, b)
    local s1 = {
        s0[1] + 0.5 * dt * k1[1], s0[2] +0.5 * dt * k1[2],
        s0[3] + 0.5 * dt * k1[3], s0[4] +0.5 * dt * k1[4]
    }
    local k2 = deriv(s1, g, l1, l2, m1, m2, b)
    local s2 = {
        s0[1] + 0.5 * dt * k2[1], s0[2] +0.5 * dt * k2[2],
        s0[3] + 0.5 * dt * k2[3], s0[4] +0.5 * dt * k2[4]
    }
    local k3 = deriv(s2, g, l1, l2, m1, m2, b)
    local s3 = {
        s0[1] + dt * k3[1], s0[2] + dt *k3[2],
        s0[3] + dt * k3[3], s0[4] + dt *k3[4]
    }
    local k4 = deriv(s3, g, l1, l2, m1, m2, b)

    state.th1 = s0[1] + dt / 6 * (k1[1] + 2 * k2[1] + 2 * k3[1] + k4[1])
    state.th2 = s0[2] + dt / 6 * (k1[2] + 2 * k2[2] + 2 * k3[2] + k4[2])
    state.w1 = s0[3] + dt / 6 * (k1[3] + 2 * k2[3] + 2 * k3[3] + k4[3])
    state.w2 = s0[4] + dt / 6 * (k1[4] + 2 * k2[4] + 2 * k3[4] + k4[4])

    local x1 = math.sin(state.th1)
    local y1 = -math.cos(state.th1)
    local x2 = x1 + math.sin(state.th2)
    local y2 = y1 - math.cos(state.th2)

    state.output = {
        x1,                                       -- [1] upper tip x
        y1,                                       -- [2] upper tip y
        x2 / 2,                                   -- [3] lower tip x
        y2 / 2,                                   -- [4] lower tip y
        (state.th1 / math.pi) % 2 - 1,            -- [5] wrapped θ1 angle
        (state.th2 / math.pi) % 2 - 1,            -- [6] wrapped θ2 angle
        math.max(-1, math.min(1, state.w1 / 10)), -- [7] ω1 velocity
        math.max(-1, math.min(1, state.w2 / 10))  -- [8] ω2 velocity
    }

    if state.is_rendering_to_ui then
        if state.graph_output == 2 then
            state.output[1] = state.output[2]
        elseif state.graph_output == 3 then
            state.output[1] = state.output[3]
        elseif state.graph_output == 4 then
            state.output[1] = state.output[4]
        elseif state.graph_output == 5 then
            state.output[1] = state.output[5]
        elseif state.graph_output == 6 then
            state.output[1] = state.output[6]
        elseif state.graph_output == 7 then
            state.output[1] = state.output[7]
        elseif state.graph_output == 8 then
            state.output[1] = state.output[8]
        end
    end

    return state
end