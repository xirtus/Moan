// Reference harness: runs every registered Airwindows algorithm (Surge XT build) and dumps
// metadata + audio for comparison with the Rust port.
#include "airwindows/AirWinBaseClass.h"
#include <cstdio>
#include <cstring>
#include <cstdlib>
#include <cmath>
#include <vector>
#include <string>
#include <new>
#include <unistd.h>
#include <sys/wait.h>

static uint32_t lcg = 12345;
static uint32_t bits(float f) { uint32_t u; memcpy(&u, &f, 4); return u; }
static float frand() { lcg = lcg * 1664525u + 1013904223u; return (lcg >> 8) / 16777216.0f; }

int main(int argc, char **argv)
{
    std::string outdir = argv[1];
    int N = 8192;
    // test signal: decaying chirp + noise bursts + silence tail; written for Rust to read
    std::vector<float> sigL(N), sigR(N);
    double ph = 0, ph2 = 0;
    for (int i = 0; i < N; ++i)
    {
        double t = i / (double)N;
        double f = 30.0 * pow(600.0, t); // 30 Hz .. 18 kHz at 44.1k
        ph += f / 44100.0; ph2 += f * 1.01 / 44100.0;
        float env = (i < N * 3 / 4) ? 1.0f : 0.0f;
        float burst = ((i / 512) % 3 == 1) ? (frand() * 2 - 1) * 0.3f : 0.f;
        sigL[i] = env * (0.6f * (float)sin(2 * M_PI * ph) + burst);
        sigR[i] = env * (0.5f * (float)sin(2 * M_PI * ph2 + 0.3) - burst * 0.5f);
    }
    {
        FILE *f = fopen((outdir + "/signal.bin").c_str(), "wb");
        fwrite(sigL.data(), 4, N, f); fwrite(sigR.data(), 4, N, f); fclose(f);
    }
    auto reg = AirWinBaseClass::pluginRegistry();
    FILE *meta = fopen((outdir + "/meta.txt").c_str(), "w");
    double srs[3] = {44100, 48000, 96000};
    for (auto &r : reg)
    {
        srand(1);
        auto aw = r.create(r.id, 44100, 2);
        int pc = aw->paramCount;
        fprintf(meta, "FX %d|%d|%s|%s|%d\n", r.id, r.displayOrder, r.groupName.c_str(), r.name.c_str(), pc);
        for (int p = 0; p < pc; ++p)
        {
            char nm[256] = {0}, lb[256] = {0};
            aw->getParameterName(p, nm);
            aw->getParameterLabel(p, lb);
            bool integ = aw->isParameterIntegral(p);
            fprintf(meta, "P %d|%s|%s|%08x|%d|%d|%d\n", p, nm, lb, bits(aw->getParameter(p)), integ ? 1 : 0,
                    aw->parameterIntegralUpperBound(p), aw->isParameterBipolar(p) ? 1 : 0);
            float vals[6] = {0.f, 0.1f, 0.25f, 0.5f, 0.77f, 1.f};
            for (int dp : {2, 6})
            {
                aw->displayPrecision = dp;
                for (float v : vals)
                {
                    char d[256] = {0};
                    if (integ) aw->getIntegralDisplayForValue(p, v, d);
                    else aw->getParameterDisplay(p, d, v, true);
                    fprintf(meta, "D %d|%d|%08x|%s\n", p, dp, bits(v), d);
                }
            }
            const char *strs[4] = {"0.5", "-3", "12", "-inf"};
            for (auto s : strs)
            {
                float f = -999;
                bool ok = aw->parseParameterValueFromString(p, s, f);
                fprintf(meta, "S %d|%s|%d|%08x\n", p, s, ok ? 1 : 0, bits(ok ? f : -999.f));
            }
        }
        for (int si = 0; si < 3; ++si)
        {
            for (int ps = 0; ps < 3; ++ps)
            {
                // each run in a fresh child so function-local statics (DubSub, DubCenter) start
                // from their initial values like the Rust port's per-instance copies
                for (int k = 0; k < (si * 3 + ps) + 1; ++k) frand(); // keep param draws distinct
                pid_t pid = fork();
                if (pid != 0) { int st; waitpid(pid, &st, 0); continue; }
                srand(1);
                auto a = r.create(r.id, srs[si], 2);
                a->sr = srs[si];
                std::vector<float> params(pc);
                for (int p = 0; p < pc; ++p)
                {
                    float v = a->getParameter(p);
                    if (ps == 1) v = frand();
                    if (ps == 2) v = (p % 2) ? 1.f : frand() * 0.3f + 0.7f;
                    params[p] = v;
                    a->setParameter(p, v);
                }
                std::vector<float> oL(N), oR(N);
                for (int i = 0; i < N; i += 4)
                {
                    float inL[4], inR[4];
                    for (int k = 0; k < 4; ++k) { inL[k] = sigL[i + k]; inR[k] = sigR[i + k]; }
                    if (a->denormBeforeProcess)
                        for (int k = 0; k < 4; ++k) { if (fabs(inL[k]) <= 2e-15) inL[k] = 0; if (fabs(inR[k]) <= 2e-15) inR[k] = 0; }
                    float *in[2] = {inL, inR};
                    float *out[2] = {&oL[i], &oR[i]};
                    a->processReplacing(in, out, 4);
                }
                char fn[512];
                snprintf(fn, 512, "%s/out_%d_%d_%d.bin", outdir.c_str(), r.id, si, ps);
                FILE *f = fopen(fn, "wb");
                int32_t n = pc;
                fwrite(&n, 4, 1, f);
                fwrite(params.data(), 4, pc, f);
                fwrite(oL.data(), 4, N, f); fwrite(oR.data(), 4, N, f);
                fclose(f);
                _exit(0);
            }
        }
    }
    fclose(meta);
    // long runs: 4 s at 44.1k, default params, signal (looped test signal) for 1 s then silence
    int NL = 176400;
    for (auto &r : reg)
    {
        pid_t pid = fork();
        if (pid != 0) { int st; waitpid(pid, &st, 0); continue; }
        srand(1);
        auto a = r.create(r.id, 44100, 2);
        a->sr = 44100;
        std::vector<float> oL(NL), oR(NL);
        for (int i = 0; i < NL; i += 4)
        {
            float inL[4], inR[4];
            for (int k = 0; k < 4; ++k)
            {
                int j = i + k;
                inL[k] = j < 44100 ? sigL[j % N] : 0.f;
                inR[k] = j < 44100 ? sigR[j % N] : 0.f;
            }
            if (a->denormBeforeProcess)
                for (int k = 0; k < 4; ++k) { if (fabs(inL[k]) <= 2e-15) inL[k] = 0; if (fabs(inR[k]) <= 2e-15) inR[k] = 0; }
            float *in[2] = {inL, inR};
            float *out[2] = {&oL[i], &oR[i]};
            a->processReplacing(in, out, 4);
        }
        char fn[512];
        snprintf(fn, 512, "%s/long_%d.bin", outdir.c_str(), r.id);
        FILE *f = fopen(fn, "wb");
        fwrite(oL.data(), 4, NL, f); fwrite(oR.data(), 4, NL, f);
        fclose(f);
        _exit(0);
    }
    return 0;
}

// Zero-fill heap allocations so members the constructors leave uninitialised read as 0 (the
// Rust port zero-initialises every field) instead of whatever a previous instance left there.
void *operator new(size_t n) { void *p = calloc(1, n ? n : 1); if (!p) throw std::bad_alloc(); return p; }
void operator delete(void *p) noexcept { free(p); }
void operator delete(void *p, size_t) noexcept { free(p); }
