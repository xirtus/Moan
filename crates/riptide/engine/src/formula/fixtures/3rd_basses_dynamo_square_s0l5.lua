function init(state)
    state.blocks_per_sec = state.samplerate / state.block_size
    state.subscriptions.macros[8] = true
    state.init_count = 0
    state.use_envelope = false

    return state
end

function process(state)
    block_count = state.init_count
    release_control = state.macros[8]

--Probably not actually the AEG/FEG release param scaling but nvm...
    release_time = 32 * pow(5.5, release_control)

    if (state.released == false) then 
        out = 1 --set output high
    else
        block_count = block_count + 1 --start counting blocks
        out = 1 --and keep output high
    end 

    --how many seconds have passed so far?
    sec_count = block_count / state.blocks_per_sec

--Just before release actually ends, reset everything.
    if (sec_count >= (release_time-.01)) then
        block_count = 0
        out = 0
    end


    state.output = out

    return state
end