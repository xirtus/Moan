-- 14 Example - Portamento Using The Shared Table
--
-- Every tutorial so far has treated each voice as an island: a voice can see its own
-- state, but never what other voices are doing. The 'shared' table changes that. It is
-- a single table visible to every Formula instance across every voice, and it persists
-- until the patch or script changes. Because every instance sees it, we key our data by
-- 'lfo_id' so two scripts running at once each get their own space and never collide.
--
-- We use it here to do something no single voice can do on its own: glide each voice out
-- of a pitch that a different voice played earlier. We keep a ring buffer of the last
-- 'poly_limit' pitches in 'shared', and each new voice claims the next slot using its
-- unique 'voice_id'. It glides from whatever pitch is in that slot, then leaves its own
-- there for later. Since the ring is 'poly_limit' slots wide, a voice glides from the
-- note that used its slot one full cycle ago and not simply the previous note.
--
-- The prelude's slew limiter (see Tutorial 13) does the gliding and Macro 1 sets its
-- the glide rate. Oscillator 1 has its keytrack disabled, we drive the pitch only from
-- this modulator.
--
-- Go ahead and play some triads with the Polyphony Limit set to 3. Each chord glides out
-- of the chord you just played, voice by voice. Or change the Polyphony Limit and loop a
-- figure of that length.

function init(state)
    -- Setup the slew limiter included in the Prelude.
    state.glide = surge.mod.Slew:new{
        samplerate = state.samplerate,
        block_size = state.block_size
    }

    state.started = false
    state.this_key = (state.key - 60) / 12

    -- Which ring slot this voice owns. 'voice_id' is unique and incrementing per voice,
    -- so consecutive notes fall into consecutive slots, wrapping at poly_limit.
    state.slot = state.voice_id % state.poly_limit

    -- Disable clamping to use the scaling of one unit per octave.
    state.clamp_output = false

    return state
end

function process(state)
    local rate = state.macros[1]

    if not state.started then
        state.started = true

        -- Shared table namespace to avoid collisions with other scripts using shared.
        shared[state.lfo_id] = shared[state.lfo_id] or {}
        local ns = shared[state.lfo_id]

        -- Setup shared data once for the first voice, the ring persists after that.
        if not ns.init then
            ns.init = true
            ns.ring = {}
        end

        local from = ns.ring[state.slot]
        if from == nil then
            from = state.this_key
        end

        -- Seat the glide at 'from': the slew snaps to its first input, so no movement yet.
        state.glide:run(from, rate)
        ns.ring[state.slot] = state.this_key
    end

    -- Slew toward our own key, gliding out of 'from'.
    local out = state.glide:run(state.this_key, rate)
    state.output = { out }

    return state
end