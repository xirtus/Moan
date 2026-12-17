# Credits

FIKH-ST by swtdr34mz. The sound core is FIKH-S's (the FM-1 mod, same author), written for that project: all sounds
are synthesized, no samples. The concept and the names of the controls follow the Forge TME VHIKK X, the reverb's
modes the Walrus Audio SLÖER; no code, sound or artwork of Forge TME or Walrus Audio is used. The panel's look is
the author's own homage to 80s car dashboards; it uses no names, logos or artwork from any film or series.

- The filter is a state-variable filter after Vadim Zavalishin's published topology-preserving form.
- The frequency shifter's 90° allpass pair uses the coefficients Olli Niemitalo published for a Hilbert transformer.

## Built on

| Project | Author | Licence | Used for |
| --- | --- | --- | --- |
| [JUCE 8](https://github.com/juce-framework/JUCE) | Raw Material Software | the JUCE 8 licence | the plugin formats, the window |
| fastmath.h from [fm1-base](https://github.com/charlesvestal/fm1-base) | Charles Vestal | MPL-2.0 | the sound core's maths (`dsp/fastmath.h`, unchanged) |
| [Fira Sans](https://github.com/mozilla/Fira) | Mozilla / Carrois | SIL OFL 1.1 | the labels |
| [Anonymous Pro](https://www.marksimonson.com/fonts/view/anonymous-pro) | Mark Simonson | SIL OFL 1.1 | the displays |
