function init(s)

    s.subscriptions.macros[6] = true -- Open string, to block vibrato
    s.subscriptions.delay = true -- 
    s.subscriptions.attack = true -- 

    -- 1. Utility

    -- 2. Create a deterministic stream of random numbers,
    --    from a seed set by the LFO EG Delay.

    -- Take the LFO EG Delay, map it to 0..127 (like MIDI 1.0 CC values), store as randSeed
    local randSeed = math.floor(s.delay * 128)
    if (randSeed == 128) then
        randSeed = 127
    end
    randSeed = randSeed + 256 -- + 256: to not be the same stream as the SLFO
    
    s.randNums = {}

    math.randomseed(randSeed)
    for i = 1, 8 do
        if (s.delay == 0) then
            -- no variation, set all to 0
           s.randNums[i] = 0
        else
            -- random number
            s.randNums[i] = math.random() 
        end
    end

    s.clamp_output = false

    return s
end

function process(s)

    outArray = {}

    local pitchVarBipolar = (s.randNums[2] - 0.5) * 2
    local pitchVarDistributed = sqrt(math.abs(pitchVarBipolar)) * math.sign(pitchVarBipolar)
    local scalePitchVar = s.attack * s.attack * 4 * (1 - s.macros[6]) -- max scale factor of 4. 0.25 attack = 1 scalePitchVar
    local pitchVarFinal = s.randNums[1] * pitchVarDistributed * scalePitchVar

    outArray[1] = pitchVarFinal -- Pitch variation ** UNASSIGNED **
    outArray[2] = (s.randNums[2] - 0.5) * 2 -- string decay
    outArray[3] = s.randNums[3] -- ** UNASSIGNED **
    outArray[4] = s.randNums[4] -- stiffness
    outArray[5] = (s.delay - 0.5) * 2 -- panning
    outArray[6] = s.randNums[6] -- Vibrato amplitude, when applied
    outArray[7] = s.randNums[7] -- ** UNASSIGNED **
    outArray[8] = s.randNums[8] -- ** UNASSIGNED **

--    s._scalePitchVar = scalePitchVar
--    s._pitchVarFinal = pitchVarFinal
    s.output = outArray
 
    return s
end