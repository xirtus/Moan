-- 02 Interacting With LFO Parameters
--
-- The 'state' input can contain a variety of information about the state of Surge XT
-- and the modulator, and you can access this in the process() block.
-- To allow you to see the 'state' object, Surge XT also provides a debugger.
-- In this Formula Editor window, press the "Show" button in the lower right corner
-- and you can see controls to Init and Step through the state.
--
-- You will see there is a collection of values in addition to 'intphase' and 'phase':
-- 'rate', 'phase', 'deform' and 'amplitude' are four values matching the sliders
-- on the left side of the LFO panel.
--
-- You can rename these four parameters from the init() function, so the sliders in
-- the LFO panel reflect what your Formula actually does with them. In this tutorial
-- we do exactly that: the init() function below renames Deform to "Pulse Width" and
-- Amplitude to "Mode", since that is how this modulator uses them. Renaming is only
-- allowed from init(), and the four nameable parameters are Rate, Phase, Deform and
-- Amplitude.
--
-- In this example, we will use these parameters to modify the output of the LFO. Take
-- this modulator and move the Pulse Width and Mode sliders to see the response. The
-- particular process we chose is: at low Mode values output a square wave, pulse width
-- modulated by Pulse Width, and at high Mode values output a sort of FM-ish sine, and
-- change suddenly when Mode crosses 0.5.
--
-- This algorithm isn't a very musical modulator, but it certainly gives you a feel for
-- using these sliders to adjust the output. In this patch, we just apply the modulator
-- to the pitch of Osc 1.

function init(state)
    -- Rename the sliders so they describe what this Formula does with them.
    state.labels = { deform = "Pulse Width", amplitude = "Mode" }
    -- Since we repurposed the Amplitude slider to "Mode", we can set the use_amplitude
    -- flag to have the LFO no longer scale the output.
    state.use_amplitude = false
    return state
end

function process(state)
    -- 'amplitude' is the slider now labeled "Mode".
    local mode = state.amplitude
    -- 'deform' is the slider now labeled "Pulse Width".
    local pw = state.deform

    -- Note that 'state.phase' is the oscillator phase. The UI control 'phase' is the
    -- start phase and is readable here as "state.startphase" if you want to use it.
    local ph = state.phase

    local out = 1

    if mode < 0.5 then
        if pw < 0 then
            out = ph < 1 + pw and 1 or -1
        else
            out = ph < pw and -1 or 1
        end
    else
        local dm = (pw + 1) * 3 + 0.1
        local pp = math.pow(ph, dm)
        out = math.sin(2 * math.pi * pp)
    end

    state.output = out

    return state
end