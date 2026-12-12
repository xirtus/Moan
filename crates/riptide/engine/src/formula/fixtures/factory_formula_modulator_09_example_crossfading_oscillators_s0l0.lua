-- 09 Example - Crossfading Oscillators
--
-- In this tutorial, we will crossfade 3 oscillators using a square root power law for
-- smooth mixing. In and of itself, this is pretty simple. We create three overlapping
-- regions in phase space and then make square root adjusted fades in those regions,
-- then map them to the levels of our oscillators.
--
-- In order to make the patch sound interesting, we also do two other things:
-- 1. We disable the rate slider of the Formula modulator. That means,
--    absent externalities, the phase will be a constant 0, so no crossfading occurs
-- 2. We use a standard smoothed random LFO (LFO 2 in this case) to drive the phase
--    so that the crossfading is random between the three sounds
--
-- If you open the Mod List, you can see that Formula 1 Out 1-3 all map to Osc levels,
-- while LFO 2 maps to the cutoff, resonance and also the phase. This creates the sort of
-- sweeping digital dreamy sound, as it smoothly but randomly moves between oscillators.
--
-- For fun, take LFO 2 and change it to a sine, a saw, a stepped random, and so on.


function init(state)
    -- Since the rate slider is disabled for this modulator, we set "use_rate" to false to
    -- disable the ghost waveform in the LFO display.
    state.use_rate = false

    return state
end

function process(state)
    local values = {}
    local t = state.phase

    -- So these are three linear ramps up and down with peaks at 0, 1/3, and 2/3
    local t0 = (t < 0.33 and 0.33 - t or (t > 0.66 and t - 0.66 or 0)) * 3
    local t1 = (t < 0.33 and t or (t > 0.33 and t < 0.66 ) and 0.66 - t or 0) * 3
    local t2 = ((t > 0.33 and t < 0.66) and t - 0.33 or t > 0.66 and 1 - t or 0) * 3

    -- These are the square roots of those, which we will use as equal power curves.
    -- Thanks to Chris S on KvR for noticing that the amplitude sliders in Surge XT's
    -- mixer are scaled as a cube power law (output = m^3). Standard power law is
    -- sqrt(1/2), so to back out of that cubic scaling from the slider we need to scale
    -- everything by 1/3
    t0 = t0 ^ (1.0 / 3.0)
    t1 = t1 ^ (1.0 / 3.0)
    t2 = t2 ^ (1.0 / 3.0)

    -- Finally, put these into our state's output
    values[1] = 2 * t0 - 1
    values[2] = 2 * t1 - 1
    values[3] = 2 * t2 - 1

    state.output = values

    return state
end