-- 13 Example - AKA More About Slew Limiters
--
-- Slew limiters can be useful in many situations, so we have added one to the Formula
-- modulator prelude. If you have quick changes you want to smooth for any reason, you
-- can use this function (more than one, if you like) to avoid adding all those lines to
-- your main script.
--
-- This demonstration patch gives Surge Duophonic behavior!
-- Playing one key sounds oscillators one and two in unison, playing two keys gives you
-- two voice polyphony! You get independent control of the high voice and low voice
-- portamento, and since the actual voice mode is monophonic, the voices get summed into
-- the filters, waveshaper and ring modulator for some truly delicious cross-modulation
-- artifacts. Go to the "Tune" menu and select "Load tuning embedded in patch",
-- the aforementioned cross-mod distortion tones are especially nice in this tuning.

function init(state)
    -- Set up a couple instances of the Slew modulator to treat the low/high voices with
    -- Note that samplerate and block_size must be passed in as shown here
    state.LowVoice = surge.mod.Slew:new{ samplerate = state.samplerate,
                                         block_size = state.block_size }
    state.HighVoice = surge.mod.Slew:new{ samplerate = state.samplerate,
                                          block_size = state.block_size }

    -- We don't want the envelope.
    state.use_envelope = false

    -- We do want more than two octaves of range.
    state.clamp_output = false

    return state
end

function process(state)
    -- Get values from first two macros for separate slew rate limits per voice
    local low_rate = state.macros[1]
    local high_rate = state.macros[2]

    -- Sustain and Release are modulated by Lowest and Highest Key, respectively
    local low_in = state.sustain
    local high_in = state.release

    -- Set up the array for the outputs
    local res = {}

    -- Now with those as arguments, let's call the function for each voice,
    -- and get the slewed values
    -- If only one rate argument is given as here, it is used for both up and down slopes
    -- If you want independent up and down rates as in Tutorial 12, you can pass another
    -- rate argument (see Prelude)
    -- If no rate argument was given, a default value is used which will smooth out
    -- some clicks, but not much more than that
    res[1] = state.LowVoice:run(low_in, low_rate)
    res[2] = state.HighVoice:run(high_in, high_rate)

    state.output = res

    return state
end