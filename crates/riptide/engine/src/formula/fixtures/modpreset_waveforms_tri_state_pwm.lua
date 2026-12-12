--[[
    Tri-state PWM

    Pulse-width modulated waveform between three states: 1, 0, -1.
]]

function init(state)
    state.labels = { deform = "Pulse Width" }

    return state
end

function process(state)
    local phase = state.phase
    local pw = state.deform * 0.5 + 0.5

    local res
    if phase < pw * 0.5 then res = 1
    elseif phase < 0.5 then res = 0
    elseif phase < 0.5 + pw * 0.5 then res = -1
    else res = 0 end

    state.output = res

    return state
end