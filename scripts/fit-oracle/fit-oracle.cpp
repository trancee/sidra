// Fit oracle harness (issue 17, ADR 0001): drives reSIDfp through its public chip API only
// and records one output sample plus OSC3/ENV3 per φ2 cycle. Never linked into sidra.
//
// Usage: fit-oracle <6581|8580> <clock_hz> < stimulus
// Stimulus lines: `w <reg> <val>` (hex) writes a register; `c <cycles>` runs cycles.
// Output: per cycle, the 16-bit little-endian sample, then OSC3, then ENV3.

#include "SID.h"
#include "siddefs-fp.h"

#include <dlfcn.h>
#include <pthread.h>

#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <iostream>
#include <sstream>
#include <string>
#include <vector>

// Determinism shim. Observed black-box: with its worker threads running concurrently the
// library's output differs run to run by a few LSB; with each thread body run to completion
// inline at spawn it is reproducible. The real thread then does nothing, so joins still work.
namespace {
void* idle(void*) { return nullptr; }
}

extern "C" int pthread_create(pthread_t* thread, const pthread_attr_t* attr,
                              void* (*start)(void*), void* arg) {
    using Create = int (*)(pthread_t*, const pthread_attr_t*, void* (*)(void*), void*);
    static const auto real = reinterpret_cast<Create>(dlsym(RTLD_NEXT, "pthread_create"));
    start(arg);
    return real(thread, attr, idle, nullptr);
}

namespace {

int fail(const std::string& message) {
    std::cerr << "fit-oracle: " << message << '\n';
    return 1;
}

}  // namespace

int main(int argc, char** argv) {
    if (argc != 3) {
        return fail("usage: fit-oracle <6581|8580> <clock_hz> < stimulus");
    }
    reSIDfp::ChipModel model;
    if (std::strcmp(argv[1], "6581") == 0) {
        model = reSIDfp::MOS6581;
    } else if (std::strcmp(argv[1], "8580") == 0) {
        model = reSIDfp::MOS8580;
    } else {
        return fail(std::string("unknown model ") + argv[1]);
    }
    const double clock = std::strtod(argv[2], nullptr);
    if (clock <= 0.0) {
        return fail(std::string("bad clock ") + argv[2]);
    }

    // The pinned T2 settings (scripts/t2-calibrate/render.sh): filter curve and range 0.5,
    // average combined waveforms. EXT IN is grounded (spec §3.10).
    reSIDfp::SID sid;
    sid.setChipModel(model);
    sid.setCombinedWaveforms(reSIDfp::AVERAGE);
    sid.setFilter6581Curve(0.5);
    sid.setFilter6581Range(0.5);
    sid.setFilter8580Curve(0.5);
    sid.enableFilter(true);
    sid.setSamplingParameters(clock, reSIDfp::DECIMATE, clock);
    sid.reset();
    sid.input(0);

    std::vector<unsigned char> out;
    std::string line;
    unsigned long number = 0;
    while (std::getline(std::cin, line)) {
        std::istringstream fields(line);
        std::string op;
        fields >> op;
        if (op == "w") {
            unsigned reg = 0;
            unsigned value = 0;
            if (!(fields >> std::hex >> reg >> value) || reg > 0x1f || value > 0xff) {
                return fail("bad write: " + line);
            }
            sid.write(static_cast<int>(reg), static_cast<unsigned char>(value));
        } else if (op == "c") {
            unsigned long cycles = 0;
            if (!(fields >> cycles)) {
                return fail("bad clock: " + line);
            }
            out.clear();
            out.reserve(cycles * 4);
            for (unsigned long i = 0; i < cycles; ++i) {
                short sample = 0;
                if (sid.clock(1, &sample) != 1) {
                    return fail("no sample for a cycle on line " + std::to_string(number + 1));
                }
                const unsigned short bits = static_cast<unsigned short>(sample);
                out.push_back(static_cast<unsigned char>(bits & 0xff));
                out.push_back(static_cast<unsigned char>(bits >> 8));
                out.push_back(sid.read(0x1b));
                out.push_back(sid.read(0x1c));
            }
            std::fwrite(out.data(), 1, out.size(), stdout);
        } else if (!op.empty()) {
            return fail("unknown command: " + line);
        }
        ++number;
    }
    return std::fflush(stdout) == 0 ? 0 : fail("write failed");
}
