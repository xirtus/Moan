function init(state)
    math.randomseed(state.songpos)
    state.n1 = math.random()
    math.randomseed(state.songpos+1)
    state.n2 = math.random()
    math.randomseed(state.songpos+2)
    state.n3 = math.random()
    math.randomseed(state.songpos+3)
    state.n4 = math.random()
    math.randomseed(state.songpos+4)
    state.n5 = math.random()
    math.randomseed(state.songpos+5)
    state.n6 = math.random()
    math.randomseed(state.songpos+6)
    state.n7 = math.random()
    math.randomseed(state.songpos+7)
    state.n8 = math.random()

    state.prior = 0

    return state
end

function process(state)
    local prior = state.prior
    local snh = {}
    local intphase = state.intphase
    snh[1] = state.n1
    snh[2] = state.n2
    snh[3] = state.n3
    snh[4] = state.n4
    snh[5] = state.n5
    snh[6] = state.n6
    snh[7] = state.n7
    snh[8] = state.n8

    if (state.intphase > prior) then 

    math.randomseed(intphase)
        snh[1] = math.random() * 2 -1
    math.randomseed(intphase+1)
        snh[2] = math.random() * 2 -1
    math.randomseed(intphase+2)
        snh[3] = math.random() * 2 -1
    math.randomseed(intphase+3)
        snh[4] = math.random() * 2 -1
    math.randomseed(intphase+4)
        snh[5] = math.random() * 2 -1
    math.randomseed(intphase+5)
        snh[6] = math.random() * 2 -1
    math.randomseed(intphase+6)
        snh[7] = math.random() * 2 -1
    math.randomseed(intphase+7)
        snh[8] = math.random() * 2 -1

        prior = prior +1
    end

    state.output = snh

    return state
end