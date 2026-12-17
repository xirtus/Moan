// SPDX-License-Identifier: MPL-2.0
// Test target only. Use in place of snapshot.cpp and Studio.cpp.
#include "PluginEditor.h"
#include "ui/Studio.cpp"
#include <cxxabi.h>
#include <iostream>

static void inspect(juce::Component& c, std::string path, bool ancestorVisible)
{
    juce::String label;
    auto* p = dynamic_cast<juce::AudioProcessorParameterWithID*>(trui::Panel::tipParam(c, label));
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
    ToorProcessor proc;
    proc.setPlayConfigDetails(0, 2, 48000.0, 512);
    proc.prepareToPlay(48000.0, 512);
    proc.setCurrentProgram(0);
    proc.studio = std::getenv("TR_SOUND") != nullptr;
    if (auto* track=std::getenv("TR_TRACK")) proc.selTrack.store(std::atoi(track));
    std::unique_ptr<juce::AudioProcessorEditor> ed(proc.createEditor());
    auto& ui = dynamic_cast<ToorEditor&>(*ed);
    ed->setConstrainer(nullptr);
    ed->setSize(1600, 1034);
    ed->setVisible(true);

    ui.getPanel().poll();
    if (std::getenv("TR_HOLD")) ui.getStudio().hold(0,2);
    if (const auto* output = std::getenv("TR_CAPTURE")) {
        auto image = ed->createComponentSnapshot(ed->getLocalBounds(), true, 2.0f);
        if (!image.isValid()) return 1;
        auto file = juce::File::getCurrentWorkingDirectory().getChildFile(output);
        juce::FileOutputStream os(file);
        if (!os.openedOk() || !os.setPosition(0) || os.truncate().failed()
            || !juce::PNGImageFormat().writeImageToStream(image, os)) return 2;
    }
    std::cout << "path\tclass\tname\tcomponent_id\tparameter_id\tlabel\tx\ty\twidth\theight\tlocal_visible\tvisible_in_tree\talpha\tenabled\n";
    inspect(*ed, "editor", true);
    using namespace trui;
    std::cerr << "role\ttrack\tindex\tparameter_id\tx\ty\twidth\theight\n";
    auto record=[&](const char* role,int track,int i,juce::Rectangle<float> r,int pi=-1){
        std::cerr << role << '\t' << track << '\t' << i << '\t' << (pi<0?juce::String():proc.param(pi)->paramID)
                  << '\t' << r.getX() << '\t' << r.getY() << '\t' << r.getWidth() << '\t' << r.getHeight() << '\n';
    };
    auto& st=ui.getStudio();
    float height=(float)st.getHeight()*Studio::SW/(float)juce::jmax(1,st.getWidth());
    for(int t=0;t<NTR;++t) {
        float y=TOP+ROW*t;
        record("name",t,-1,{0,y,METER_X,ROW});
        record("mute",t,-1,{MUTE_X,y,26,ROW},pidx(t,TP_MUTE));
        for(int k=0;k<NSTRIP;k++) {
            int p=STRIP_TP[k];
            if(trackHas(t,p)) record("knob",t,k,knobR(t,k),pidx(t,p));
        }
        for(int s=0;s<NSTEP;s++) record("step",t,s,cellR(t,s));
        record("pad",t,-1,padR(t,height));
        record("length",t,-1,{lenX(proc.pattern().v[proc.curVar.load()].last[t])-6,y,12,ROW});
    }
    for(int s=0;s<NSTEP;s++) record("accent",-1,s,accR(s));
    for(int v=0;v<NVAR;v++) record("variation",-1,v,varR(v));
    record("swing",-1,-1,SWING_R,gidx(G_SWING));
    record("copy",-1,-1,COPY_R);
    record("paste",-1,-1,PASTE_R);
    record("clear",-1,-1,CLEAR_R);
    for(int i=0;i<3;i++) record("held-field",-1,i,fieldR(i));
    return 0;
}
