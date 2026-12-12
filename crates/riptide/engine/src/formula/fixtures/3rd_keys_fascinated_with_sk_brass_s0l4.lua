function init(modstate)
    -- this function is called at the creation of each LFO (so voice on etc...)
    -- and allows you to adjust the modstate with pre-calculated values
    return modstate
end

function init(state)
    state.priorintphase = -1 -- the prior int phase we saw
    state.priorphase = 0
    state.cacheout = 0
    state.alpha = 0;
    return state
end

function process(state)
    if (state.intphase ~= state.priorintphase) then
        state.priorintphase = state.intphase
        state.cacheout = math.random() * 2 - 1
        state.alpha = 0
    end

    d = state.deform
    if (d <= 0) then 
        d = 0.7
    end

    if (state.phase > d and state.priorphase < d) then
        state.alpha = 0.02
    end
    state.priorphase = state.phase
    state.cacheout = state.cacheout * ( 1 - state.alpha )

    state.output = state.cacheout
    return state
end