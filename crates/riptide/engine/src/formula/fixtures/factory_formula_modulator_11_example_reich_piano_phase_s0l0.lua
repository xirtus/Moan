-- 11 Example - Reich - Piano Phase
--
-- The first motif of famous 1967 minimalist duet by Steve Reich.
--
-- Most of the action comes in making a fake 'second' phase which runs ahead, and using
-- the envelopes in the Sine oscillator and the mixer as modulation targets.
--
-- As with tutorial 10, we've documented this one a little less so that you can have
-- more fun. First thing you might want to do is to just latch it for about 4 minutes!

function init(state)
    -- e f# b c#' d' f# e c#' b f# d' c#
    state.theme = { 4, 6, 11, 13, 14, 6, 4, 13, 11, 6, 14, 13 }
    state.env = surge.mod.AHDEnvelope:new{ a = 0.05, h = 0.3, d = 0.3 }

    -- These control the 'runahead'
    state.dp = 0
    state.dip = 0
    state.ddp = 0
    state.ipcd = 0

    return state
end

function process(state)
    local idx = state.cycle % #(state.theme)
    local tn = (state.theme[idx + 1] - 4) / 12

    -- Here's the phase shifting
    -- Hint: dp is change in phase, dip is change in intphase
    -- ddp is change in dp. Can you figure out how it works?
    if state.cycle - state.ipcd == 72 and state.ddp == 0 then
        state.ddp = 0.00005
    end

    local phase2 = state.phase + state.dp

    local off = 0

    if phase2 > 1 then
        phase2 = phase2 - 1
        off = 1
    end

    local iphase2 = state.cycle + state.dip + off
    local idx2 = iphase2 % #(state.theme)
    local tn2 = (state.theme[idx2 + 1] - 4) / 12

    if state.ddp > 0 then
        state.dp = state.dp + state.ddp
    end

    if state.dp > 1 then
        state.dp = 0
        state.dip = state.dip + 1
        state.ddp = 0
        state.ipcd = state.cycle
    end

    local res = {}
    res[1] = tn
    res[2] = state.env:at(state.phase)
    res[3] = tn2
    res[4] = state.env:at(phase2)

    state.output = res

    return state
end