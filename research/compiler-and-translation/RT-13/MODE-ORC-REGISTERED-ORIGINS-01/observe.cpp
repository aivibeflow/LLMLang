// Appended to the pinned ORC probe's helper prefix by check.py.
#include <algorithm>
#include <set>

#include <llvm/ExecutionEngine/JITEventListener.h>
#include <llvm/ExecutionEngine/Orc/RTDyldObjectLinkingLayer.h>
#include <llvm/ExecutionEngine/SectionMemoryManager.h>

// The GDB JIT interface exposes the current list of registered symbol files.
extern "C" {
struct RegisteredCode {
    RegisteredCode *next;
    RegisteredCode *previous;
    const char *symbol_file;
    uint64_t size;
};
struct Registration {
    uint32_t version;
    uint32_t action;
    RegisteredCode *relevant;
    RegisteredCode *first;
};
extern Registration __jit_debug_descriptor;
}

namespace {
std::set<std::uintptr_t> ReturnAddresses;

extern "C" __attribute__((noinline)) void record(uint32_t value) {
    ReturnAddresses.insert(reinterpret_cast<std::uintptr_t>(__builtin_return_address(0)));
    collect(value);
}

void require(bool condition, const char *message) {
    if (!condition) {
        std::cerr << message << '\n';
        std::exit(1);
    }
}

void run_revision(llvm::orc::LLJIT &jit, const char *path, const char *symbol_file,
                  const std::vector<std::array<uint32_t, 3>> &cases, llvm::ExitOnError &checked) {
    const auto &registration = __jit_debug_descriptor;
    require(registration.version == 1 && registration.first == nullptr, "initial JIT list is occupied");
    auto context = std::make_unique<llvm::LLVMContext>();
    llvm::SMDiagnostic diagnostic;
    auto module = llvm::parseAssemblyFile(path, diagnostic, *context);
    if (!module) {
        diagnostic.print("registered-origin fixture", llvm::errs());
        std::exit(1);
    }
    module->setDataLayout(jit.getDataLayout());
    verify(*module);
    optimize(*module, llvm::OptimizationLevel::O3);
    verify(*module);
    auto tracker = jit.getMainJITDylib().createResourceTracker();
    checked(jit.addIRModule(tracker, llvm::orc::ThreadSafeModule(std::move(module), std::move(context))));
    auto target = checked(jit.lookup("probe_0"));
    auto entry = target.toPtr<Entry>();
    const auto *registered = registration.first;
    require(registration.action == 1 && registered && registered == registration.relevant &&
                !registered->next && !registered->previous && registered->size > 64 &&
                registered->size < 1024 * 1024,
            "unexpected registration state or symbol-file size");
    {
        std::ofstream output(symbol_file, std::ios::binary);
        output.write(registered->symbol_file, registered->size);
        require(output.good(), "could not retain registered symbol file");
    }
    std::cout << "register " << registration.version << ' ' << registration.action << ' '
              << target.getValue() << ' ' << registered->size << '\n';
    ReturnAddresses.clear();
    for (const auto &test : cases) {
        uint32_t slot = 0xabad1234;
        auto status = entry(test[0], test[1], test[2], record, &slot);
        std::cout << "check " << status << ' ' << slot;
        for (auto effect : Events)
            std::cout << ' ' << effect;
        std::cout << '\n';
        Events.clear();
    }
    require(ReturnAddresses.size() == 2, "expected two distinct callback return PCs");
    std::cout << "returns";
    for (const auto address : ReturnAddresses) {
        require(address >= target.getValue() && address < target.getValue() + 4096,
                "callback return PC is outside the tested entry range");
        std::cout << ' ' << address - target.getValue();
    }
    std::cout << '\n';
    checked(tracker->remove());
    require(registration.action == 2 && registration.first == nullptr, "removed JIT entry is still registered");
    std::cout << "unregister " << registration.action << ' ' << (registration.first == nullptr) << '\n';
}
}

int main(int argc, char **argv) {
    if (argc != 6 || llvm::InitializeNativeTarget() || llvm::InitializeNativeTargetAsmPrinter())
        return 1;
    std::ifstream vectors(argv[1]);
    std::vector<std::array<uint32_t, 3>> cases;
    uint32_t a, b, enabled;
    while (vectors >> a) {
        require(bool(vectors >> b >> enabled), "invalid case row");
        cases.push_back({a, b, enabled});
    }
    require(vectors.eof() && cases.size() == 4596, "unexpected case roster");
    llvm::ExitOnError checked;
    auto *listener = llvm::JITEventListener::createGDBRegistrationListener();
    require(listener != nullptr, "GDB registration listener unavailable");
    llvm::orc::JITTargetMachineBuilder target(llvm::Triple("x86_64-unknown-linux-gnu"));
    target.setCPU("x86-64");
    target.setCodeGenOptLevel(llvm::CodeGenOptLevel::Aggressive);
    auto jit = checked(llvm::orc::LLJITBuilder().setJITTargetMachineBuilder(std::move(target))
        .setObjectLinkingLayerCreator([listener](llvm::orc::ExecutionSession &session,
                                                const llvm::Triple &) {
            auto layer = std::make_unique<llvm::orc::RTDyldObjectLinkingLayer>(
                session, [] { return std::make_unique<llvm::SectionMemoryManager>(); });
            layer->registerJITEventListener(*listener);
            return layer;
        }).create());
    run_revision(*jit, argv[2], argv[3], cases, checked);
    run_revision(*jit, argv[4], argv[5], cases, checked);
}
