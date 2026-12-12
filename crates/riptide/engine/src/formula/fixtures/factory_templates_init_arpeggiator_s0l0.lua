function init(state)
    -- Config
    state.distance = 12 -- Amount of semitones to transpose each pattern repetition

    -- Initialize shared table namespace
    shared[state.lfo_id] = shared[state.lfo_id] or {}
    local ns = shared[state.lfo_id]

    -- Setup shared data
    if not ns.voice then
        ns.voice = {}
        ns.sorted_order = {}
        ns.this_cycle = -1
        ns.prior_cycle = -1
        ns.pass = 0
        ns.new_entry = false

        ns.mode_names = { "Ascending Pitch", "Descending Pitch", "Play Order", "Reverse Play Order" }
        ns.mode_count = #ns.mode_names
        ns.range_count = 5
        ns.retrigger_names = { "Off", "On" }

        -- Insert voice at end of table
        function ns:insert_voice(id, key, songpos)
            table.insert(self.voice, { id = id, key = key, last_active = songpos })
            self.new_entry = true
            return #self.voice
        end

        -- Voice table housekeeping
        function ns:update_voice(id, key, songpos)
            local voice = self.voice

            -- Once per process cycle flag
            local new_cycle = self.this_cycle ~= songpos
            if new_cycle then
                self.prior_cycle = self.this_cycle
                self.this_cycle = songpos
            end

            -- Single reverse pass: remove stale voices and refresh the current one
            local found = false
            for i = #voice, 1, -1 do
                local v = voice[i]
                if new_cycle and v.last_active < self.prior_cycle and v.id ~= id then
                    table.remove(voice, i)
                elseif v.id == id then
                    v.last_active = songpos
                    found = true
                end
            end

            -- Insert the new voice in the voice table
            if not found then
                self:insert_voice(id, key, songpos)
            end
        end

        -- Remove a voice by id (used when a voice releases)
        function ns:remove_voice(id)
            local voice = self.voice
            for i = #voice, 1, -1 do
                if voice[i].id == id then
                    table.remove(voice, i)
                    return true
                end
            end
            return false
        end

        function ns:order_voices(mode)
            for i = 1, #self.voice do self.sorted_order[i] = self.voice[i] end
            for i = #self.voice + 1, #self.sorted_order do self.sorted_order[i] = nil end
            if mode == 1 then -- Ascending
                table.sort(self.sorted_order, function(a, b) return a.key < b.key end)
            elseif mode == 2 then -- Descending
                table.sort(self.sorted_order, function(a, b) return a.key > b.key end)
            elseif mode == 4 then -- Reverse
                table.sort(self.sorted_order, function(a, b) return a.id > b.id end)
            end
            -- Play Order leave as id-sorted
            return self.sorted_order
        end

        -- Rate slider to clock numerator/denominator
        ns.LOG_4_3 = math.log(4 / 3, 2)
        ns.LOG_3_2 = math.log(3 / 2, 2)

        function ns:rate_to_clock(rate)
            local i = math.floor(rate)
            local f = rate - i
            local exp, n, d = i, 1, 1

            if math.abs(f - ns.LOG_4_3) < 1e-4 then
                n, d, exp = 1, 3, exp + 2
            elseif math.abs(f - ns.LOG_3_2) < 1e-4 then
                n, d, exp = 3, 1, exp - 1
            end

            if exp >= 0 then
                return n * 2 ^ exp, d
            else
                return n, d * 2 ^ -exp
            end
        end
    end

    -- Labels
    local mode = math.min(math.floor(state.startphase * ns.mode_count) + 1, ns.mode_count)
    local range = math.min(math.floor((state.deform + 1) * 0.5 * ns.range_count), ns.range_count - 1)
    local retrigger = state.amplitude >= 0.5 and 1 or 0

    state.labels = {
        phase = "Mode: " .. ns.mode_names[mode],
        deform = "Range: " .. range + 1,
        amplitude = "Retrigger: " .. ns.retrigger_names[retrigger + 1]
    }

    -- Initialize state table variables
    state.osc_volume = 1
    state.osc_pitch = 0
    state.aeg_sustain = 0
    state.clock = surge.mod.ClockDivider:new{ numerator = 1, denominator = 1 }

    state.clamp_output = false
    state.use_envelope = false
    state.use_amplitude = false
    state.use_rate = false

    return state
end

function process(state)
    -- Skip UI calls
    if state.is_rendering_to_ui then
        state.output = 0
        return state
    end

    -- Shared table namespace
    shared[state.lfo_id] = shared[state.lfo_id] or {}
    local ns = shared[state.lfo_id]

    -- Update params
    local mode = math.min(math.floor(state.startphase * ns.mode_count) + 1, ns.mode_count)
    local range = math.min(math.floor((state.deform + 1) * 0.5 * ns.range_count), ns.range_count - 1)
    local retrigger = state.amplitude >= 0.5 and 1 or 0

    local gate_length = clamp(state.macros[1], 0, 1)
    local sustain_level = clamp(state.macros[2], 0, 1)
    local clock = state.clock

    if state.last_rate ~= state.rate then
        state.last_rate = state.rate
        clock.numerator, clock.denominator = ns:rate_to_clock(state.rate)
    end

    -- Voice table housekeeping
    local id = state.voice_id
    local key = state.key
    local songpos = state.songpos

    -- Bail out on released voices
    if state.released then
        ns:remove_voice(id)
        state.output = { 0, state.osc_volume, state.osc_pitch, state.aeg_sustain }
        return state
    end

    ns:update_voice(id, key, songpos)

    -- Advance clock
    local songpos_cycle = math.floor(songpos)
    local songpos_frac = songpos - songpos_cycle
    clock:tick(songpos_cycle, songpos_frac)

    local clockpos = clock.intphase + clock.phase
    local this_beat = clock.intphase
    local newbeat = clock.newbeat

    if newbeat and not state.start_beat then
        -- First newbeat at note-on is a partial step so skip it
        state.start_beat = true
    elseif newbeat and ns.prior_beat ~= this_beat then
        -- Once every beat, find the id of the voice that should retrigger next
        ns.prior_beat = this_beat
        -- local order = ns:order_voice(mode)
        local order = ns:order_voices(mode)
        local n = #order

        -- In retrigger mode a new note plays next
        local jumped = false
        if retrigger == 1 and ns.new_entry then
            ns.active_id = order[1].id
            ns.pass = 0
            jumped = true
        end
        ns.new_entry = false

        if not jumped then
            local pos
            for i = 1, n do
                if order[i].id == ns.active_id then pos = i break end
            end
            local nextpos = (pos and (pos % n) + 1) or 1
            ns.active_id = order[nextpos].id

            if nextpos == 1 then
                ns.pass = ns.pass + 1
                if ns.pass > range then
                    ns.pass = 0
                end
            end
        end
    end

    -- Fire if it's me
    if newbeat and state.start_beat and id == ns.active_id then
        state.osc_volume = 0
        state.osc_pitch = ns.pass * state.distance
        state.aeg_sustain = sustain_level
        state.sustain_off_at = clockpos + gate_length

        state.retrigger_AEG = true
        state.retrigger_FEG = true

        -- print(("key: %d, songpos: %.5f, pass: %d, pitch: %d, id: %d, poly: %d"):format(key, songpos, ns.pass, key + state.osc_pitch, id, #ns.voice))
    end

    -- Drop AEG sustain back to 0 once the gate window has elapsed
    if state.sustain_off_at and clockpos >= state.sustain_off_at then
        state.aeg_sustain = 0
        state.sustain_off_at = nil
    end

    -- Output
    state.output = { 0, state.osc_volume, state.osc_pitch, state.aeg_sustain }

    return state
end