#include "tuning.h"
struct StandardTuning : public TuningState {
    int t[128];
    StandardTuning() { for(int mn=0;mn<128;++mn) t[mn]=50857777 + ((1<<24)/12)*mn; }
    int32_t midinote_to_logfreq(int mn) override { return t[mn]; }
};
std::shared_ptr<TuningState> createStandardTuning() { return std::make_shared<StandardTuning>(); }
void dexed_trace(const char *source, const char *fmt, ...) {}
