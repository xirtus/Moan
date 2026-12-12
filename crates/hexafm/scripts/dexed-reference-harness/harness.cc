// Reference renderer: Dexed's own C++ core, used only to verify the Rust port bit-for-bit.
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <vector>
#include "synth.h"
#include "exp2.h"
#include "sin.h"
#include "freqlut.h"
#include "env.h"
#include "pitchenv.h"
#include "lfo.h"
#include "porta.h"
#include "controllers.h"
#include "dx7note.h"
#include "fm_core.h"
#include "EngineMkI.h"
#include "EngineOpl.h"
#include "libMTSClient.h"
bool MTS_HasMaster(MTSClient*) { return false; }
double MTS_NoteToFrequency(MTSClient*, char, char) { return 0; }

static uint8_t normparm(uint8_t value, char max) { if (value <= max) return value; return ((float)value)/255 * max; }
static void unpack(const uint8_t* bulk, uint8_t* ret) {
  for (int op=0;op<6;op++){ for(int i=0;i<11;i++){ uint8_t c=bulk[op*17+i]&0x7F; ret[op*21+i]=normparm(c,99);} 
    char lr=bulk[op*17+11]&0xF; ret[op*21+11]=lr&3; ret[op*21+12]=(lr>>2)&3; char d=bulk[op*17+12]&0x7F; ret[op*21+13]=d&7;
    char k=bulk[op*17+13]&0x1F; ret[op*21+14]=k&3; ret[op*21+15]=(k>>2)&7; ret[op*21+16]=normparm(bulk[op*17+14]&0x7F,99);
    char f=bulk[op*17+15]&0x3F; ret[op*21+17]=f&1; ret[op*21+18]=(f>>1)&0x1F; ret[op*21+19]=normparm(bulk[op*17+16]&0x7F,99); ret[op*21+20]=(d>>3)&0xF; if(ret[op*21+20]>14) ret[op*21+20]=14; }
  for(int i=0;i<8;i++) ret[126+i]=normparm(bulk[102+i]&0x7F,99);
  ret[134]=bulk[110]&0x1F; char o=bulk[111]&0xF; ret[135]=o&7; ret[136]=o>>3;
  ret[137]=normparm(bulk[112]&0x7F,99); ret[138]=normparm(bulk[113]&0x7F,99); ret[139]=normparm(bulk[114]&0x7F,99); ret[140]=normparm(bulk[115]&0x7F,99);
  char l=bulk[116]&0x7F; ret[141]=l&1; ret[142]=(l>>1)&7; if(ret[142]>5) ret[142]=5; ret[143]=l>>4 & 7; ret[144]=bulk[117]&0x7F; if(ret[144]>48) ret[144]=48;
  for(int i=0;i<10;i++) ret[145+i]=bulk[118+i]&0x7F; ret[155]=0x3F;
}
int main(int argc, char** argv) {
  // args: syxfile voice engine(0,1,2) note vel blocks keyup_block wheel
  FILE* f=fopen(argv[1],"rb"); std::vector<uint8_t> d(4104); fread(d.data(),1,4104,f); fclose(f);
  int voice=atoi(argv[2]), eng=atoi(argv[3]), note=atoi(argv[4]), vel=atoi(argv[5]), blocks=atoi(argv[6]), ku=atoi(argv[7]), wheel=atoi(argv[8]);
  uint8_t p[156]; unpack(&d[6+voice*128], p);
  double sr=48000; Exp2::init(); Tanh::init(); Sin::init(); Freqlut::init(sr); Lfo::init(sr); PitchEnv::init(sr); Env::init_sr(sr); Porta::init_sr(sr);
  FmCore msfa; EngineMkI mki; EngineOpl opl;
  Controllers c; c.pitch_cc=0x2000; c.pitch_range_up=2; c.pitch_range_dn=2; c.pitch_step=0; c.masterTune=0;
  c.modwheel_cc=wheel; c.foot_cc=0; c.breath_cc=0; c.aftertouch_cc=0; c.portamento_enable_cc=false; c.portamento_cc=0; c.portamento_gliss_cc=false;
  c.wheel.range=50; c.wheel.pitch=true; c.at.range=50; c.at.amp=true; c.mpeEnabled=false; c.refresh();
  c.core = eng==1 ? (FmCore*)&mki : eng==2 ? (FmCore*)&opl : &msfa;
  Lfo lfo; memset(&lfo,0,sizeof(lfo)); lfo.reset(p+137); lfo.keydown();
  Dx7Note n(createStandardTuning(), nullptr); n.init(p, note, vel, 1, &c);
  if (p[136]) n.oscSync();
  int32_t buf[N];
  for (int b=0;b<blocks;b++){ if(b==ku) n.keyup(); memset(buf,0,sizeof(buf)); int32_t lv=lfo.getsample(), ld=lfo.getdelay(); n.compute(buf,lv,ld,&c); fwrite(buf,4,N,stdout); }
}
