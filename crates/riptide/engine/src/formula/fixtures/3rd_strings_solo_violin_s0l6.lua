function init(s)

    s.subscriptions.macros[6] = true -- Open string, to block vibrato

    -- 1. Utility

    -- 2. Create a deterministic stream of random numbers,
    --    from a seed set by the LFO EG Delay.

    -- Take the LFO EG Delay, map it to 0..127 (like MIDI 1.0 CC values), store as randSeed
    local randSeed = math.floor(s.delay * 128) 
    if (randSeed == 128) then
        randSeed = 127
    end

    
    s.randNums = {}

    math.randomseed(randSeed)
    for i = 1, 2 do
        if (s.delay == 0) then
            -- no variation, set all to 0
           s.randNums[i] = 0
        else
            -- random number
            s.randNums[i] = math.random() 
        end
    end

    return s
end

function process(s)

    local outArray = {}

    local pitchVarBipolar = (s.randNums[2] - 0.5) * 2
    local pitchVarDistributed = sqrt(math.abs(pitchVarBipolar)) * math.sign(pitchVarBipolar)
    local scalePitchVar = s.attack * s.attack * 4 * (1 - s.macros[6]) -- max scale factor of 4. 0.25 attack = 1 scalePitchVar
    local pitchVarFinal = s.randNums[1] * pitchVarDistributed * scalePitchVar

    outArray[1] = pitchVarFinal -- Pitch variation 

    outArray[3] = s.randNums[1] -- body resonance frequency -- needs to be SLFO to drive FX

    s.output = outArray

return s
end