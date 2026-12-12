--[[
    Logistic Map

    Classic discrete chaos system: x = r*x*(1-x)

    Iterates the map at a controllable rate, with the Parameter r slider adjusting the system.
]]

function init(state)
    -- Setup
    state.x_prev = 0.5
    state.x_next = 0.5
    state.phase_acc = 1

    -- Labels
    state.labels = { phase = "Chaos", deform = "Slew" }

    return state
end

function process(state)
    local r = 3.3 + state.startphase * 0.699999 -- 3.3 .. 3.999999

    -- Phase accumulator
    local dt = state.block_size / state.samplerate * 2 ^ state.rate
    state.phase_acc = state.phase_acc + dt

    -- Advance map by however many iterations have accumulated
    while state.phase_acc >= 1 do
        state.x_prev = state.x_next
        state.x_next = r * state.x_next * (1 - state.x_next)
        state.phase_acc = state.phase_acc - 1.0
    end

    -- Slew: lerp between previous and next iteration value
    local slew = (state.deform + 1) * 0.5 -- 0% = stepped, 100% = smooth
    local lerp_t = slew * state.phase_acc
    state.x = state.x_prev + lerp_t * (state.x_next - state.x_prev)

    -- Output
    state.output = state.x * 2 - 1

    return state
end