// SPDX-License-Identifier: MPL-2.0
// Native audit only. Include the donor implementation to read the actual binding table.
#include "PluginEditor.cpp"
#include <cxxabi.h>
#include <iostream>

static void inspect(Component& c,std::string path,bool parentVisible,Fr4nkyPanel& panel)
{
    const CDef* d=nullptr;
    if(auto* k=dynamic_cast<Knob*>(&c)) d=&k->def;
    if(auto* b=dynamic_cast<Btn*>(&c)) d=&b->def;
    if(auto* s=dynamic_cast<Sel*>(&c)) d=&s->def;
    if(auto* r=dynamic_cast<Readout*>(&c)) d=&r->def;
    int p=d?d->param:-1;
    String label=d?tipKey(panel,*d):String();
    if(auto* sp=dynamic_cast<SlotPlate*>(&c)) {
        p=panel.slotParam(sp->mod);
        label=panel.styleOf(sp->mod).donor;
    }
    int status=0;
    auto* cls=abi::__cxa_demangle(typeid(c).name(),nullptr,nullptr,&status);
    bool visible=c.isVisible() && parentVisible;
    auto b=c.getBounds();
    std::cout<<path<<'\t'<<(cls?cls:typeid(c).name())<<'\t'<<c.getName()<<'\t'<<c.getComponentID()<<'\t'
             <<(p<0?String():String(info(p).id))<<'\t'<<label.replaceCharacters("\r\n\t","   ")<<'\t'
             <<b.getX()<<'\t'<<b.getY()<<'\t'<<b.getWidth()<<'\t'<<b.getHeight()<<'\t'<<c.isVisible()<<'\t'
             <<visible<<'\t'<<c.getAlpha()<<'\t'<<c.isEnabled()<<'\n';
    std::free(cls);
    for(int i=0;i<c.getNumChildComponents();++i)
        inspect(*c.getChildComponent(i),path+"/"+std::to_string(i),visible,panel);
}

int main(int argc,char** argv)
{
    ScopedJuceInitialiser_GUI gui;
    Fr4nkyProcessor proc;
    proc.loadFactory(0);
    proc.setPlayConfigDetails(0,2,48000.0,512);
    proc.prepareToPlay(48000.0,512);
    std::unique_ptr<AudioProcessorEditor> ed(proc.createEditor());
    ed->setSize(Fr4nkyPanel::W,Fr4nkyPanel::H);
    ed->setVisible(true);
    Fr4nkyPanel* pn=nullptr;
    for(auto* c:ed->getChildren()) if(auto* p=dynamic_cast<Fr4nkyPanel*>(c)) pn=p;
    if(!pn) return 2;
    auto poll=[&](){for(auto* part:pn->live) part->poll();pn->timerCallbackForShot();};
    auto state=[&](String name){
        poll();
        inspect(*ed,name.toStdString(),true,*pn);
        for(int i=0;i<Fr4nkyPanel::NMODULE;++i){
            auto b=pn->moduleRect(i),r=pn->plateOf(i);
            int sp=pn->slotParam(i);
            std::cerr<<name<<'\t'<<i<<'\t'<<pn->moduleTitle(i)<<'\t'<<pn->styleOf(i).donor<<'\t'
                     <<(sp<0?String():String(info(sp).id))<<'\t'<<(sp<0?-1:(int)proc.value(sp))<<'\t'<<pn->isEmpty(i)
                     <<'\t'<<b.toString()<<'\t'<<r.toString()<<'\n';
        }
    };
    poll();
    std::cout<<"path\tclass\tname\tcomponent_id\tparameter_id\tlabel\tx\ty\twidth\theight\tlocal_visible\tvisible_in_tree\talpha\tenabled\n";
    if(argc>1 && String(argv[1])=="palette") {
        for(int i=-2;i<Fr4nkyPanel::NMODULE;++i) std::cout<<"skin "<<i<<" "<<dart::skinMean(i).toString()<<'\n';
        for(int i=0;i<dart::NART;++i) std::cout<<"art "<<i<<" "<<dart::meanColour(i).toString()<<" "<<dart::hasKnobs(i)<<'\n';
        return 0;
    }
    if(argc>1 && String(argv[1])=="modes") {
        for(int m=0;m<Fr4nkyPanel::NMODULE;++m) {
            int p=pn->slotParam(m);
            if(p<0) continue;
            float original=proc.value(p);
            for(int n=(int)info(p).lo;n<=(int)info(p).hi;++n) {
                proc.setValue(p,(float)n);
                if((int)proc.value(p)!=n) return 3;
                state(String(info(p).id)+"="+String(n));
            }
            proc.setValue(p,original);
        }
        return 0;
    }
    if(argc>1) {
        int index=std::atoi(argv[1]);
        for(int m=0;m<Fr4nkyPanel::NMODULE;++m) {
            int p=pn->slotParam(m);
            if(p>=0) proc.setValue(p,(float)jlimit((int)info(p).lo,(int)info(p).hi,index));
        }
    }
    state("editor");
    for(auto* c:pn->getChildren()) {
        if(auto* tp=dynamic_cast<TouchPlates*>(c))
            for(int i=0;i<12;++i) std::cerr<<"key\t"<<i<<'\t'<<tp->plate(i).toString()<<'\n';
        if(auto* bar=dynamic_cast<PresetBar*>(c))
            for(auto r:{bar->prevBox(),bar->nextBox(),bar->nameBox(),bar->saveBox(),bar->shareBox()})
                std::cerr<<"preset\t"<<r.toString()<<'\n';
    }
    if(auto* file=std::getenv("FK_CAPTURE")){
        auto image=ed->createComponentSnapshot(ed->getLocalBounds(),true,2.0f);
        FileOutputStream os(File::getCurrentWorkingDirectory().getChildFile(file));
        if(!os.openedOk()||!os.setPosition(0)||os.truncate().failed()||!PNGImageFormat().writeImageToStream(image,os)) return 4;
    }
    return 0;
}
