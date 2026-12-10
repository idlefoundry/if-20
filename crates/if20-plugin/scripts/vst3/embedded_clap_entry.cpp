// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Idle Foundry Ltd.
//
// Self-contained CLAP entry proxy for Linux and Windows VST3 bundles wrapped by
// clap-wrapper. Resolves and loads the .clap binary embedded inside the VST3
// bundle at <bundle>/Contents/Resources/<EMBEDDED_CLAP_FILENAME> so the .vst3
// works standalone without requiring a separate CLAP installation.

#include <clap/clap.h>

#include <filesystem>
#include <mutex>
#include <string>

#if defined(_WIN32)
#  ifndef NOMINMAX
#    define NOMINMAX 1
#  endif
#  ifndef WIN32_LEAN_AND_MEAN
#    define WIN32_LEAN_AND_MEAN 1
#  endif
#  include <windows.h>
#else
#  include <dlfcn.h>
#endif

#ifndef EMBEDDED_CLAP_FILENAME
#  error "EMBEDDED_CLAP_FILENAME must be defined"
#endif

namespace {

std::mutex g_mutex;
int g_refcount = 0;
const clap_plugin_entry_t *g_inner = nullptr;
#if defined(_WIN32)
HMODULE g_module = nullptr;
#else
void *g_module = nullptr;
#endif

std::filesystem::path embedded_clap_path() {
#if defined(_WIN32)
  HMODULE self = nullptr;
  if (!GetModuleHandleExW(
          GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS |
              GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
          reinterpret_cast<LPCWSTR>(&embedded_clap_path), &self)) {
    return {};
  }
  std::wstring buf(512, L'\0');
  for (;;) {
    DWORD len = GetModuleFileNameW(self, buf.data(), static_cast<DWORD>(buf.size()));
    if (len == 0) {
      return {};
    }
    if (len < buf.size() - 1) {
      buf.resize(len);
      break;
    }
    if (buf.size() >= 32768) {
      return {};
    }
    buf.resize(buf.size() * 2);
  }
  // <bundle>/Contents/<arch>-win/<Name>.vst3 -> <bundle>/Contents/Resources/<Name>.clap
  std::filesystem::path self_path(buf);
  return self_path.parent_path().parent_path() / L"Resources" /
         std::filesystem::path(EMBEDDED_CLAP_FILENAME);
#else
  Dl_info info{};
  if (!dladdr(reinterpret_cast<const void *>(&embedded_clap_path), &info) ||
      !info.dli_fname || info.dli_fname[0] == '\0') {
    return {};
  }
  // <bundle>/Contents/<arch>-linux/<Name>.so -> <bundle>/Contents/Resources/<Name>.clap
  std::filesystem::path self_path(info.dli_fname);
  return self_path.parent_path().parent_path() / "Resources" / EMBEDDED_CLAP_FILENAME;
#endif
}

std::string path_to_utf8(const std::filesystem::path &p) {
#if defined(_WIN32)
  const std::wstring &w = p.native();
  if (w.empty()) {
    return {};
  }
  int needed = WideCharToMultiByte(CP_UTF8, 0, w.data(), static_cast<int>(w.size()),
                                   nullptr, 0, nullptr, nullptr);
  if (needed <= 0) {
    return {};
  }
  std::string out(static_cast<size_t>(needed), '\0');
  WideCharToMultiByte(CP_UTF8, 0, w.data(), static_cast<int>(w.size()),
                      out.data(), needed, nullptr, nullptr);
  return out;
#else
  return p.string();
#endif
}

bool CLAP_ABI embedded_init(const char * /*plugin_path*/) {
  std::lock_guard<std::mutex> lock(g_mutex);
  if (g_refcount > 0 && g_inner != nullptr) {
    ++g_refcount;
    return true;
  }

  std::filesystem::path clap_path = embedded_clap_path();
  if (clap_path.empty()) {
    return false;
  }

  if (g_inner == nullptr) {
#if defined(_WIN32)
    HMODULE mod = LoadLibraryExW(clap_path.c_str(), nullptr, LOAD_WITH_ALTERED_SEARCH_PATH);
    if (!mod) {
      mod = LoadLibraryW(clap_path.c_str());
    }
    if (!mod) {
      return false;
    }
    auto *entry = reinterpret_cast<const clap_plugin_entry_t *>(
        GetProcAddress(mod, "clap_entry"));
    if (!entry) {
      FreeLibrary(mod);
      return false;
    }
    g_module = mod;
    g_inner = entry;
#else
    void *mod = dlopen(clap_path.c_str(), RTLD_LOCAL | RTLD_LAZY);
    if (!mod) {
      return false;
    }
    auto *entry = reinterpret_cast<const clap_plugin_entry_t *>(
        dlsym(mod, "clap_entry"));
    if (!entry) {
      dlclose(mod);
      return false;
    }
    g_module = mod;
    g_inner = entry;
#endif
  }

  if (!clap_version_is_compatible(g_inner->clap_version) ||
      !g_inner->init || !g_inner->get_factory) {
    return false;
  }

  std::string utf8_path = path_to_utf8(clap_path);
  if (!g_inner->init(utf8_path.c_str())) {
    return false;
  }

  g_refcount = 1;
  return true;
}

void CLAP_ABI embedded_deinit(void) {
  const clap_plugin_entry_t *inner = nullptr;
  {
    std::lock_guard<std::mutex> lock(g_mutex);
    if (g_refcount <= 0) {
      return;
    }
    --g_refcount;
    if (g_refcount == 0) {
      inner = g_inner;
    }
  }
  if (inner != nullptr && inner->deinit != nullptr) {
    inner->deinit();
  }
  // Intentionally retain g_module/g_inner rather than calling FreeLibrary/dlclose here:
  // ~Clap::Library() may execute during static teardown or Windows DllMain(DLL_PROCESS_DETACH),
  // where unloading a nested DSO risks loader-lock deadlock or out-of-order static destruction.
}

const void *CLAP_ABI embedded_get_factory(const char *factory_id) {
  const clap_plugin_entry_t *inner = nullptr;
  {
    std::lock_guard<std::mutex> lock(g_mutex);
    if (g_refcount <= 0 || g_inner == nullptr) {
      return nullptr;
    }
    inner = g_inner;
  }
  return inner->get_factory ? inner->get_factory(factory_id) : nullptr;
}

}  // namespace

extern "C" CLAP_EXPORT const clap_plugin_entry_t clap_entry = {
    CLAP_VERSION,
    embedded_init,
    embedded_deinit,
    embedded_get_factory,
};
