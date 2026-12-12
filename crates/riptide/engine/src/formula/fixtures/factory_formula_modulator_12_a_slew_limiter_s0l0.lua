-- 12 Example - A Slew Limiter
--
-- This modulator acts as a slew limiter: it follows an input but caps how fast it can
-- move, so sudden jumps become smooth ramps. We read the input from the Amplitude slider,
-- which we rename to "Input" and set 'use_amplitude' to false so the LFO doesn't scale
-- the output by it (like in Tutorial 2). We then use the first two macros to set the
-- slew rates - Macro 1 for rising, Macro 2 for falling.


function init(state)
    state.sec_per_block = state.block_size / state.samplerate
    state.block_per_sec = 1 / state.sec_per_block
    state.slewprior = 0
    state.use_amplitude = false
    state.labels = { amplitude = "Input" }

    return state
end

function process(state)
    local input = state.amplitude
    local m1 = state.macros[1]
    local m2 = state.macros[2]

    -- What we are solving for here is: if we start at 0 and aim for 1,
    -- we want the number of seconds to reach 1 to be controlled by the macro.
    -- Let's assume with the macro at 0 it takes 1 second,
    -- and with the macro at 1 it takes 0.01 seconds
    -- How many blocks will it take? Well:
    local maxsec = 1
    local minsec = 0.01
    local maxmin = maxsec - minsec
    local second1 = maxsec - maxmin * m1
    local second2 = maxsec - maxmin * m2

    -- Convert seconds to blocks: seconds * blocks_per_second
    local block1 = second1 * state.block_per_sec
    local block2 = second2 * state.block_per_sec

    -- Then the maximum we let it do is the amount it calibrated by a move from 0 to 1
    local maxUp = 1.0 / block1
    local maxDn = 1.0 / block2

    local delta = input - state.slewprior

    if delta > maxUp then
        delta = maxUp
    end

    if delta < -maxDn then
        delta = -maxDn
    end

    state.slewprior = state.slewprior + delta
    state.output = state.slewprior

    return state
end