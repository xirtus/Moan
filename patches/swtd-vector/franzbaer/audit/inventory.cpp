// SPDX-License-Identifier: MPL-2.0
// Test target only. Use in place of tools/render/ui_test.cpp.
#include "PluginEditor.h"
#include <cxxabi.h>
#include <iostream>

static void inspect(juce::Component& c, std::string path, bool ancestorVisible, FbProcessor& proc)
{
    juce::String label;
    auto* control=dynamic_cast<fb_ui::Control*>(&c);
    auto* p=control ? dynamic_cast<juce::AudioProcessorParameterWithID*>(proc.param(control->index())) : nullptr;
    int status = 0;
    auto* cls = abi::__cxa_demangle(typeid(c).name(), nullptr, nullptr, &status);
    auto r = c.getBounds();
    const bool visible = ancestorVisible && c.isVisible();
    std::cout << path << '\t' << (cls ? cls : typeid(c).name()) << '\t' << c.getName() << '\t'
              << c.getComponentID() << '\t' << (p ? p->paramID : juce::String()) << '\t'
              << (p ? p->name : label) << '\t' << r.getX() << '\t' << r.getY() << '\t'
              << r.getWidth() << '\t' << r.getHeight() << '\t' << c.isVisible() << '\t' << visible << '\t' << c.getAlpha() << '\t' << c.isEnabled() << '\n';
    std::free(cls);
    for (int i = 0; i < c.getNumChildComponents(); ++i)
        inspect(*c.getChildComponent(i), path + "/" + std::to_string(i), visible, proc);
}

int main()
{
    juce::ScopedJuceInitialiser_GUI gui;
    FbProcessor proc;
    proc.setPlayConfigDetails(0, 2, 48000.0, 512);
    proc.prepareToPlay(48000.0, 512);
    proc.setCurrentProgram(0);
    proc.selected.store(I_BD1);
    std::unique_ptr<juce::AudioProcessorEditor> ed(proc.createEditor());
    auto& ui = dynamic_cast<FbEditor&>(*ed);
    ed->setConstrainer(nullptr);
    ed->setSize(1876, 1150);
    ed->setVisible(true);

    auto& panel=ui.getPanel();
    panel.mode=static_cast<fb_ui::Panel::Mode>(std::getenv("FB_MODE")?std::atoi(std::getenv("FB_MODE")):0);
    panel.shift=std::getenv("FB_SHIFT")!=nullptr;
    panel.refresh();
    if (const auto* output = std::getenv("FB_CAPTURE")) {
        auto image = ed->createComponentSnapshot(ed->getLocalBounds(), true, 2.0f);
        if (!image.isValid()) return 1;
        auto file = juce::File::getCurrentWorkingDirectory().getChildFile(output);
        juce::FileOutputStream os(file);
        if (!os.openedOk() || !os.setPosition(0) || os.truncate().failed()
            || !juce::PNGImageFormat().writeImageToStream(image, os)) return 2;
    }
    std::cout << "path\tclass\tname\tcomponent_id\tparameter_id\tlabel\tx\ty\twidth\theight\tlocal_visible\tvisible_in_tree\talpha\tenabled\n";
    inspect(*ed, "editor", true, proc);
    return 0;
}
