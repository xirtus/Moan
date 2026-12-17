// SPDX-License-Identifier: MPL-2.0
// Test target only. Use in place of snapshot.cpp and Studio.cpp.
#include "PluginEditor.h"
#include "ui/Studio.cpp"
#include <cxxabi.h>
#include <iostream>

static void inspect(juce::Component& c, std::string path, bool ancestorVisible)
{
    juce::String label;
    auto* p = dynamic_cast<juce::AudioProcessorParameterWithID*>(hzui::Panel::tipParam(c, label));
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
    HzProcessor proc;
    proc.setCurrentProgram(1);
    proc.setPlayConfigDetails(0, 2*(1+hz::NVOICE), 48000.0, 512);
    proc.prepareToPlay(48000.0, 512);

    std::unique_ptr<juce::AudioProcessorEditor> ed(proc.createEditor());
    auto& ui = dynamic_cast<HzEditor&>(*ed);
    ed->setConstrainer(nullptr);
    ed->setSize(1600, 956);
    ed->setVisible(true);

    ui.getPanel().poll();
    auto image = ed->createComponentSnapshot(ed->getLocalBounds(), true, 2.0f);
    if (!image.isValid()) return 1;
    if (const auto* output = std::getenv("HZ_CAPTURE")) {
        auto file = juce::File::getCurrentWorkingDirectory().getChildFile(output);
        juce::FileOutputStream os(file);
        if (!os.openedOk() || !os.setPosition(0) || os.truncate().failed()
            || !juce::PNGImageFormat().writeImageToStream(image, os)) return 2;
    }
    std::cout << "path\tclass\tname\tcomponent_id\tparameter_id\tlabel\tx\ty\twidth\theight\tlocal_visible\tvisible_in_tree\talpha\tenabled\n";
    inspect(*ed, "editor", true);
    using namespace hzui;

    auto& panel = ui.getPanel();
    std::cerr << "view\ttrack\tgroup\tslot\tparameter_id\tname\tspecial\tx\ty\twidth\theight\n";
    auto emit = [&](const char* view, int track, const juce::String& group, int slot, int idx,
                    const juce::String& name, int special, juce::Rectangle<float> r) {
        const auto* param = proc.param(idx);
        std::cerr << view << '\t' << track << '\t' << group << '\t' << slot << '\t'
                  << (param ? param->paramID : juce::String()) << '\t' << name << '\t' << special << '\t'
                  << r.getX() << '\t' << r.getY() << '\t' << r.getWidth() << '\t' << r.getHeight() << '\n';
    };
    for (int t=0; t<hz::NTR; ++t) {
        proc.selTrack.store(t);
        for (int k=0; k<7; ++k)
            emit("Studio",t,"strip",k,hz::pidx(t,k<2 ? hz::TP_SRC0+k : KTP[k-2]),"", -1,knobR(t,k));
        for (int held : {-1,0}) {
            panel.heldStep=held;
            for (int pg=0; pg<Panel::NPAGE; ++pg) {
                panel.page=static_cast<Panel::Page>(pg);
                for (int k=0; k<8; ++k) {
                    const auto slot=panel.slot(k);
                    emit(held<0 ? "Panel":"Held",t,juce::String(pg),k,slot.param,slot.name,slot.special,{});
                }
            }
        }
        for (const auto& gr : Edit::groups()) {
            const float cw=juce::jmin(84.0f,(gr.w-16.0f)/(float)gr.tps.size());
            for (int k=0; k<(int)gr.tps.size(); ++k) {
                const int tp=gr.tps[(size_t)k];
                const auto idx=gr.global ? hz::gidx(tp) : hz::pidx(t,tp);
                const float x=gr.x+8.0f+(gr.w-16.0f-cw*(float)gr.tps.size())*0.5f+cw*(float)k;
                auto label=proc.param(idx)->name;
                if (juce::String(gr.name)=="SYNTH") label=hz::MACH_KNOB[proc.machineOf(t)][k];
                emit("Edit",t,gr.name,k,idx,label,-1,{x,gr.y+28.0f,cw,100.0f});
            }
        }
    }
    return 0;
}
