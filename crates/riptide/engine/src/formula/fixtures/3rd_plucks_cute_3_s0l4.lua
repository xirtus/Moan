function init(state)
    state.counter = -1000000
    return state
end

function process(state)
    local cycle = state.cycle
    local next = {}

    if cycle ~= state.counter then
        for i=1,5 do
            next[i] = random() * 2 -1
        end
        out = next
        state.counter = state.cycle
    end

    state.output = out

    return state
end