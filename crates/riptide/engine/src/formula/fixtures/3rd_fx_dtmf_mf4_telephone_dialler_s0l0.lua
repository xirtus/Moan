function init(m)
    m.subscriptions.macros[1] = true
    m.subscriptions.macros[2] = true

    m.fRef = 440 -- plays at the correct pitch when note A5 is played

    -- Tone counter
    m.priorintphase = -1
    m.currentDigitIndex = 0

    -- MTMF spec from https://en.wikipedia.org/wiki/Dual-tone_multi-frequency_signaling
    m.grid = '123A456B789C*0#D' -- dimensions: row (large step), col (increment)
    
    m.rowFrequencies = { 697, 770, 852, 941 }
    m.colFrequencies = { 1209, 1336, 1477, 1633 }

    m.number = '08755501942'

    m.output = { 0, 0 } -- establish the output as an array

    m.clamp_output = false
    return m
end

function process(m)
    local t = m.phase
    local res = { m.output[1], m.output[2] } -- TODO: check this works between iterations.
    -- TODO: if output states are preserved between iteratins, do we need res = {...}?

    if m.intphase ~= m.priorintphase then
        m.priorintphase = m.intphase
        m.currentDigitIndex = m.currentDigitIndex + 1
    end 
    
    if (t < m.macros[1]) and (m.currentDigitIndex <= #m.number) then
        res[1] = 1
        local digit = m.number:sub(m.currentDigitIndex, m.currentDigitIndex)
        local index = m.grid:find(digit)
        
        if (index) then 
            local col = (index - 1) % #m.colFrequencies + 1
            local row = floor((index - 1) / #m.colFrequencies) + 1
            local f1 = log(m.rowFrequencies[row] / m.fRef) / log(2)
            local f2 = log(m.colFrequencies[col] / m.fRef) / log(2)
            res[2] = f1
            res[3] = f2
        end
    else
        res[1] = 0
    end

    m.output = res
    -- output 1: tones on/off
    -- output 2: frequency 1
    -- output 3: frequency 2

    return m
end