function init(state)

    state.slew = surge.mod.Slew:new{samplerate = state.samplerate,
                                    block_size = state.block_size}
    return state
end

function process(state)
    local slew = state.slew
    local vals = {}
    local t = slew:run(state.phase)

    t0 = (t < 0.5 and 0.5 - t or 0) * 2
    t1 = ((t < 0.5 and t) or (t >= 0.5 - t and 1 - t)) * 2
    t2 = (t > 0.5 and t - 0.5 or 0) * 2

    t0 = (t0)^(1.0/3.0)
    t1 = (t1)^(1.0/3.0)
    t2 = (t2)^(1.0/3.0)

    vals[1] = 2 * t0 - 1
    vals[2] = 2 * t1 - 1
    vals[3] = 2 * t2 - 1

    state.output = vals
    return state
end