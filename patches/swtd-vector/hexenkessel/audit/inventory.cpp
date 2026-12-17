// SPDX-License-Identifier: MPL-2.0
// Test target only. Use in place of snapshot.cpp and Studio.cpp.
#include "PluginEditor.h"
#include "ui/Studio.cpp"
#include <cxxabi.h>
#include <iostream>

static void inspect(juce::Component& c, std::string path, bool ancestorVisible)
{
    juce::String label;
    auto* p = dynamic_cast<juce::AudioProcessorParameterWithID*>(hkui::Panel::tipParam(c, label));
    int status = 0;
    auto* cls = abi::__cxa_demangle(typeid(c).name(), nullptr, nullptr, &status);
    auto r = c.getBounds();
    const bool visible = ancestorVisible && c.isVisible();
    std::cout << path << '\t' << (cls ? cls : typeid(c).name()) << '\t' << c.getName() << '\t'
              << c.getComponentID() << '\t' << (p ? p->paramID : juce::String()) << '\t'
              << (p ? p->name : label) << '\t' << r.getX() << '\t' << r.getY() << '\t'
              << r.getWidth() << '\t' << r.getHeight() << '\t' << c.isVisible() << '\t' << visible << '\n';
    std::free(cls);
    for (int i = 0; i < c.getNumChildComponents(); ++i)
        inspect(*c.getChildComponent(i), path + "/" + std::to_string(i), visible);
}

int main()
{
    juce::ScopedJuceInitialiser_GUI gui;
    HexenkesselProcessor proc;
    proc.setPlayConfigDetails(0, 2, 48000.0, 512);
    proc.prepareToPlay(48000.0, 512);
    std::unique_ptr<juce::AudioProcessorEditor> ed(proc.createEditor());
    auto& ui = dynamic_cast<HexenkesselEditor&>(*ed);
    ed->setSize(1496, 771);
    ed->setVisible(true);
    ui.getPanel().setShiftForTest(std::getenv("SHIFT") != nullptr);
    ui.getPanel().poll();
    auto image = ed->createComponentSnapshot(ed->getLocalBounds(), true, 1.0f);
    if (!image.isValid()) return 1;
    std::cout << "path\tclass\tname\tcomponent_id\tparameter_id\tlabel\tx\ty\twidth\theight\tlocal_visible\tvisible_in_tree\n";
    inspect(*ed, "editor", true);
    using namespace hkui;
    std::cerr << "track\tslot\tstrip\tparameter_id\tlabel\tx\ty\twidth\theight\n";
    for (int t=0; t<hk::NINST; ++t)
        for (int k=0; k<nKnobs(t); ++k) {
            auto r = k < NSTRIP ? knobR(t,k) : moreR(k-NSTRIP);
            auto* p = proc.param(hk::LOCK_PARAM[t][k]);
            std::cerr << t << '\t' << k << '\t' << (k<NSTRIP ? "main" : "more") << '\t' << p->paramID << '\t'
                      << p->name << '\t' << r.getX() << '\t' << r.getY() << '\t' << r.getWidth() << '\t' << r.getHeight() << '\n';
        }
    return 0;
}
