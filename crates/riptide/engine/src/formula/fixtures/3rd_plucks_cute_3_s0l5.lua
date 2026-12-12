function init(state)
    state.subscriptions.voice = true

    state.startkey = 38
    state.endkey = 65
    state.dkey_inv = 1.0 / (state.endkey - state.startkey + 1)

    return state
end

function process(state)
   
    local v = 0

    if (state.key < state.startkey) then
        v = 0
    elseif (state.key > state.endkey) then
        v = 1
    else
        kd = state.key - state.startkey
        v = kd * state.dkey_inv
    end
    state.output = v
    return state
end