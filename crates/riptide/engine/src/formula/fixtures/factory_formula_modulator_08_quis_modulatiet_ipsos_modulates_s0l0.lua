-- 08 Quis Modulatiet Ipsos Modulates
--
-- With apologies to everyone who can properly conjugate and decline in Latin!
--
-- All the examples so far have shown the Formula modulator predominantly as a source
-- for modulation. Examples with macros and voice state showed some inputs, but Formula
-- has a way to attach to any modulation source using the Surge XT modulation matrix by
-- semi-abusing the LFO EG controls.
--
-- In Tutorial 5, we showed a modulator which was driven by the LFO EG. It set
-- 'use_envelope' to false and just read the parameter values as, well, values.
-- But those envelope parameters can be modulated by other things. This allows you to
-- start doing things which are akin to mod mappers - namely, remapping other modulators,
-- especially when combined with vector outputs.
--
-- Here we remap the FEG and AEG, as well as LFOs 2 and 3. We do this by modulating
-- Delay and Attack by FEG and AEG fully, then modulating Decay and Sustain fully bipolar
-- with LFO 2 and LFO 3, then we go to town.
--
-- Of course, this modulation won't show up in the display so you need to hear it. We can
-- do this by attaching each of the vector outputs to each oscillator's pitch, or the
-- filter cutoff. But you could also choose more creative routings, of course!
--
-- This tutorial also shows the 'clamp_output' parameter. By default, Formula modulators
-- are clamped to +/-1, but we can skip that here to allow the modulator output to
-- overshoot. Be careful, though!


function init(state)
    state.use_envelope = false -- since we are using the envelope as inputs
    state.clamp_output = false

    return state
end

function process(state)
    -- Open the Mod List and you can see these attachments
    local feg = state.delay
    local aeg = state.attack
    local lfo2 = state.decay
    local lfo3 = state.sustain

    local res = { 0, 0, 0, 0 }
    res[1] = feg * feg
    res[2] = sqrt(aeg)
    res[3] = lfo2 * lfo2 * lfo2
    res[4] = lfo3 > 0 and lfo2 or lfo3

    state.output = res

    return state
end