// SPDX-License-Identifier: MPL-2.0
// Test target only. Use in place of snapshot.cpp and Panel.cpp.
#include "PluginEditor.h"
#include "ui/Panel.cpp"
#include <cxxabi.h>
#include <iostream>

static void inspect(juce::Component& c, std::string path, bool ancestorVisible)
{
    juce::String label;
    auto* p = dynamic_cast<juce::AudioProcessorParameterWithID*>(plui::Panel::tipParam(c, label));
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
        inspect(*c.getChildComponent(i), path + "/" + std::to_string(i), visible);
}

int main()
{
    juce::ScopedJuceInitialiser_GUI gui;
    PilsnerProcessor proc;
    proc.setPlayConfigDetails(0, 2, 48000.0, 512);
    proc.prepareToPlay(48000.0, 512);
    proc.setCurrentProgram(1);
    std::unique_ptr<juce::AudioProcessorEditor> ed(proc.createEditor());
    auto& ui = dynamic_cast<PilsnerEditor&>(*ed);
    ed->setConstrainer(nullptr);
    ed->setSize(1600, 946);
    ed->setVisible(true);

    ui.getPanel().poll();
    auto image = ed->createComponentSnapshot(ed->getLocalBounds(), true, 2.0f);
    if (!image.isValid()) return 1;
    if (const auto* output = std::getenv("PL_CAPTURE")) {
        auto file = juce::File::getCurrentWorkingDirectory().getChildFile(output);
        juce::FileOutputStream os(file);
        if (!os.openedOk() || !os.setPosition(0) || os.truncate().failed()
            || !juce::PNGImageFormat().writeImageToStream(image, os)) return 2;
    }
    std::cout << "path\tclass\tname\tcomponent_id\tparameter_id\tlabel\tx\ty\twidth\theight\tlocal_visible\tvisible_in_tree\talpha\tenabled\n";
    inspect(*ed, "editor", true);
    std::cerr << "direction\tindex\tlabel\tx\ty\n";
    for(const auto& post : plui::posts())
        std::cerr << (post.output?"out":"in") << '\t' << post.index << '\t' << plui::postName(post.output, post.index) << '\t' << post.x << '\t' << post.y << '\n';
    return 0;
}
