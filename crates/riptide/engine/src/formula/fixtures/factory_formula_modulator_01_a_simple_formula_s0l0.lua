-- Tutorial 01
--
-- This most basic patch takes this Formula modulator and uses it to modulate the
-- pulse width of the Modern oscillator and the cutoff and resonance of filter 1 set
-- to lowpass. It does this using the standard Surge XT modulation facilities. If you
-- right-click on the "FORM 1.1" button, you will see these modulation routings.
--
-- The formula provides the values which the modulator uses. It does this by providing
-- a 'process' function. The 'process' function takes in a Lua table and returns that
-- table with modified values. An instance of an LFO (so, per-voice for regular LFO,
-- or per scene for S-LFO) will get the same 'state' in each process call, so if you
-- choose to write to it, you will get that written value in the next call.
-- More on that in Tutorial 02.
--
-- The most important contract of the 'process' method is that it updates the 'output'
-- value of the state and returns the 'state' table.
--
-- 'state' is also populated with values pertaining to your position in the song and
-- other elements of Surge XT. In this example, we will use the two most basic values
-- of state: the "phase", which is a value between 0 and 1 for how far along a particular
-- cycle you are, and the "cycle", which tells you how many cycles you have executed.
-- How quickly the phase and intphase advance is controlled by the LFO rate, just like
-- for any other modulator.
--
-- Here we will use the phase to make a square wave, and intphase to morph it into a saw.


function process(state)
    -- First, let's calculate a bipolar saw and square
    local saw = state.phase * 2 - 1

    -- Most languages have a ternary if. In C++ it is a ? b : c.
    -- In some other languages if just returns a value.
    -- The idiom in Lua is "condition and true-value or false-value".
    -- This turns out to be very useful to make pulse waves around phase,
    -- and we use it here to make a square wave (pulse with 50% duty cycle)
    local square = state.phase < 0.5 and -1 or 1

    -- Now calculate the output which transitions from square to saw.
    -- As intphase increases from 0 to 10, we transition.
    -- Above 10 cycles stay at square.
    -- So take the cycle and clamp it and divide it by 10
    local cycleclamp = limit_range(state.cycle, 0, 10) / 10

    -- Finally, store the calculated output into the state for return
    state.output = saw * cycleclamp + square * (1 - cycleclamp)

    return state
end