-- 03 The Init Function And State
--
-- The init() function gives you an opportunity to add elements to the 'state' table at
-- modulator startup (voice on, S-LFO starts, and so on). These elements will stay in the
-- state for your instance and be available in the process() block.
--
-- This leads to the pattern of 'set up state and configuration in init()', then 'read and
-- morph it in process()', a common pattern with more complicated modulators.
--
-- In this example, we use the modulator to play some major scale notes in a certain
-- pattern by setting the pattern in init(), then advancing it based on cycle in the
-- process() block.
--
-- At the same time, we adjust the tuning by a small random amount every cycle.
-- This means we need to know when cycle changes value, so we store 'priorcycle'
-- as a state variable and look for it to change in the process() block. So:


function init(state)
    state.notes = { 0, 4, 5, 7, 5, 10, 5, -2, -5 }
    state.priorcycle = -1 -- the prior cycle we saw
    state.current_note = 0
    state.tuneadj = 0 -- how much to adjust the outbound note

    -- Once this is done, if you open the debugger you will see each of these
    -- values in the state. You can add whatever you want to the state as
    -- you run your modulator, but remember to return it from init()!
    return state
end

function process(state)
    -- First check: have we advanced to a new cycle?
    if state.cycle ~= state.priorcycle then

        -- If we have then update our prior
        state.priorcycle = state.cycle

        -- Use math.random() to adjust the tuning
        state.tuneadj = math.random(-5, 5) / (5 * 12 * 8) -- eighth step of randomness

        -- Update our current note
        state.current_note = state.current_note + 1

        -- prefixing array name with # is how you get array length in Lua
        if state.current_note > #state.notes then
            state.current_note = 1
        end
    end

    -- We just output the current note / 12, then map it to the pitch of an oscillator
    -- with modulation amount set to 12 in order to get tonal adjustment
    state.output = state.notes[state.current_note] / 12 + state.tuneadj

    return state
end