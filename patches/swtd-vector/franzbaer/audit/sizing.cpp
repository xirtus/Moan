// SPDX-License-Identifier: MPL-2.0
#include "PluginEditor.h"
#include <iostream>
int main(){
    juce::ScopedJuceInitialiser_GUI gui;
    const int W=fb_ui::Panel::W,H=fb_ui::Panel::H;
    auto* display=juce::Desktop::getInstance().getDisplays().getPrimaryDisplay();
    std::cout << "Work area " << display->userArea.toString() << '\n';
    int failures=0;
    for(int percent : {100,90,65,70}) {
        int width=W*percent/100,height=H*percent/100;
        FbProcessor p;
        int actual=0,reopened=0,fresh=0;
        { FbEditor e(p); e.setSize(width,height); actual=e.getWidth(); }
        { FbEditor e(p); reopened=e.getWidth(); }
        { FbProcessor p2; FbEditor e(p2); fresh=e.getWidth(); }
        std::cout << percent << "% requested " << width << " actual " << actual << " reopened " << reopened
                  << " fresh " << fresh << '\n';
        if(std::abs(actual-reopened)>2 || std::abs(actual-fresh)>2 || (percent<75 && std::abs(width-actual)>2)) ++failures;
    }
    return failures!=0;
}
