-- 06 Macros And Voice Parameters
--
-- If we are a voice LFO, some voice parameters are available in the state.
-- The macro values are also available in the state.
--
-- Here we make a single output modulator, which we then bind to the pitch of Osc 1 and
-- Filter 1 Cutoff, so it is pretty clear as you play the keyboard.
--
-- For notes below MIDI note 60 (middle C) we output a sawtooth, for notes at or above
-- we output a square wave.
--
-- We also use the first two macros. Macro 1 is used to adjust the pulse width
-- of the square wave, but leaves the saw unchanged. Macro 2 adds a sine wave on top,
-- independent of key.


function process(state)
    local key = state.key -- key which triggered this voice
    local p = state.phase

    local pulsewidth = state.macros[1]
    local pwsinmix = state.macros[2]
    local pwout = 1

    if key >= 60 then
        pwout = p < (pulsewidth * 0.8 + 0.1) and -1 or 1
    else
        pwout = p * 2 - 1
    end

    -- Tip: math functions are injected globally in the sandbox, so 'sin' works without the 'math.' prefix.
    local sinout = -sin(p * pi * 2)

    state.output = (1 - pwsinmix) * pwout + pwsinmix * sinout

    return state
end