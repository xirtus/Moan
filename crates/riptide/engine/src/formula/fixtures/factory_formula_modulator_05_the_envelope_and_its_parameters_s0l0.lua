-- 05 The Envelope And Its Parameters
--
-- The Formula modulator can take inputs from a variety of places. In addition to the
-- four core LFO controls ('rate', 'phase', 'deform', 'amplitude'), you also get the
-- LFO EG controls (DAHDSR), normalized to the 0...1 range.
--
-- In the normal case, using those values to adjust our modulator will run the LFO EG as well.
-- We may want that in some cases, but if we want to use DAHDSR as arbitrary inputs,
-- we need to turn off the LFO EG to prevent it from affecting our output.
-- We can do that in the init() function by setting 'state.use_envelope' to false.
--
-- Once that setup is done, we can use LFO EG parameters as we would any other input in
-- our calculation, and we can modulate or automate or MIDI learn them using whatever we
-- want. In this example, we keep the values just as user editable sliders which change
-- the output of the modulator in various ways.


function init(state)
    -- Set 'use_envelope' to false to disable the LFO EG being applied to the output
    -- Change this to true and press Apply to see its effect
    state.use_envelope = false

    return state
end

function process(state)
    -- Use the first three values
    -- Play around with those envelope sliders to see the change in the output
    local p1 = state.delay
    local p2 = state.attack
    local p3 = state.hold

    -- Make three phases using 'cycle / phase' combinations
    -- Then just make a goofy combo
    local phase = state.phase
    local triphase = (state.cycle % 3 + state.phase) / 3
    local quadphase = (state.cycle % 4 + state.phase) / 4

    local onesqr = phase < (p1 * 0.8 + 0.1) and 0.5 or -0.5
    local threesaw = (triphase * 2 - 1) * p2
    local foursin = math.sin(2.0 * math.pi * quadphase) * p3 * 0.5

    state.output = onesqr + threesaw + foursin

    return state
end