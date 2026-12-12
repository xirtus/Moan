-- This formula modulator uses a tuning table, and writes a set of 8 frequencies
-- for a set of notes on that scale. A macro can control the offset, which slides
-- a window over the scale.
--
-- To wire this formula to the Resonator FX:
-- 1. For all your resonators, set Resonator:Frequencies to baseFrequency.
--    Use 'Extend Range' on each Frequency slider.
-- 2. Decide the modulation range you'll use. 4 octaves is practically safe.
-- 3. Modulate the first Resonator:Frequency from the first output of this formula LFO.
--    Use a modulation value that is 4 octaves higher than (16x) your baseFrequency,
--    for example, for C5 baseFrequency, modulate to 4186.009044809584 Hz.
-- 4. Repeat for the other pairs of output and Resonator:Frequency.
-- 5. If you have more than 8 resonators (that's nearly 3 FX slots), you can use more.
--    Use another Formula LFO containing this code to get another 8 output, set
--    resonanceOffset (below) to 8, and repeat steps 3-4.
-- 6. If you make the controlling macros Bipolar, then you can use frequencies below
--    baseFrequency.

function init(modstate)
    -- this function is called at the creation of each LFO (so voice on etc...)
    -- and allows you to adjust the modstate with pre-calculated values

    -- Config: patch interface. Change these to match your patch.
    modstate["offsetMacroIndex"] = 6 -- macro number, for the macro that controls offset.
    modstate["resonanceOffset"] = 0 -- for this macro, which resonances you want as outputs.
    modstate["octaveSpread"] = 1 -- number of octaves that the modulator covers, in resonator:frequency.

    -- Config: tuning
    modstate["baseScale"] = { -- todo: change this when we have acces to tuning data
        -- frequencies Hz
        261.625565300599, -- C5
        279.382378570512,
        294.328760963173,
        310.074744059969,
        331.11985608357,
        348.834087067465,
        372.509838094016,
        392.438347950898,
        419.073567855768,
        441.49314144476,
        465.112116089953,
        496.679784125355
    }
    modstate["cycleMultiplier"] = 2 -- every cycle of the scale, the factor that a frequency multiplies by.

    -- Subscriptions
    modstate["subscriptions"]["macros"][modstate["offsetMacroIndex"]] = true

    -- Calculations
    modstate["baseFrequency"] = modstate["baseScale"][1] -- unmodulated resonator:frequency

    return modstate
end

function process(modstate)
    local maxOutputs = 7
    local macroOffsetNotes = math.floor(modstate["macros"][modstate["offsetMacroIndex"]] * #modstate["baseScale"] * modstate["octaveSpread"])
    local offset = macroOffsetNotes + modstate["resonanceOffset"]
    local resonances = { }
    local readindex, octaveIndex, freqMultiplier, frequency, normalizedFrequency
    local moduloOffset = #modstate["baseScale"] * 20 -- makes modulo work for negative offsets

    -- Calculate modulation values on Resonator:Frequency
    for freqCount = 1, maxOutputs, 1 do -- 8 outputs

        -- Calculate the entry in the scaling table and the octave.
        baseScaleIndex = (moduloOffset + offset + freqCount - 1) % #modstate["baseScale"] + 1
        octaveIndex = math.floor((offset + freqCount - 1) / #modstate["baseScale"])
        freqMultiplier = math.pow(modstate["cycleMultiplier"], octaveIndex)

        -- Calculate the frequency.
        frequency = modstate["baseScale"][baseScaleIndex] * freqMultiplier

        -- Scale frequency to 0..1, based on the octaveSpread.
        normalizedFrequency = math.log(frequency / modstate["baseFrequency"]) / (math.log(modstate["cycleMultiplier"]) * modstate["octaveSpread"])

        resonances[freqCount] = normalizedFrequency

    end

    modstate["output"] = resonances
    return modstate
end
