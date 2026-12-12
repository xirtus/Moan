function process(state)
    -- Outputs are:
    -- 1: bass drum pitch sweep - sharp downward triangle
    -- 2: bass drum level - hold and then drop
    -- 3: snare level - bass drum level a bit tighter and shifted
    -- 4: hi-hat level - alternating length downward saws

    local val = { 0, 0, 0, 0 }

    local p = state.phase
    local c = state.cycle

    if c % 2 == 0 then
        -- On beat - bass drum hit with a pitch sweep and hold
        val[1] = p < 0.1 and (0.1-p) * 10 or 0
        val[2] = p < 0.2 and 1 or (p < 0.4 and (0.4-p) * 5 or 0)
    end

    if c % 2 == 1 then
        -- Off beat - snare hit
       val[3] = p < 0.1 and 1 or (p < 0.3 and (0.3-p)*5 or 0)
    end

    -- Hi-hat offbeats long short long short
    local onb = p < 0.2 and (0.2-p)*5 or 0
    local ofb = (p > 0.5 and p < 0.6) and (0.6-p)*10 or 0
    val[4] = onb + ofb

    state.output = val

    return state
end