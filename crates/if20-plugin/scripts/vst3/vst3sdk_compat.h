// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Idle Foundry Ltd.
//
// Compatibility shim between clap-wrapper (which references `iid` inside
// Steinberg's DEFINE_INTERFACES block in wrapasvst3.h) and Steinberg VST3 SDK
// v3.8.1_build_84 (which renamed DEFINE_INTERFACES' parameter from `iid` to
// `_iid` in base/source/fobject.h).
#pragma once

#ifdef __cplusplus
#  if defined(_WIN32) && !defined(NOMINMAX)
#    define NOMINMAX 1
#  endif
#  include <base/source/fobject.h>
#  ifdef DEFINE_INTERFACES
#    undef DEFINE_INTERFACES
#    define DEFINE_INTERFACES                                                                 \
      Steinberg::tresult PLUGIN_API queryInterface(const Steinberg::TUID _iid, void **obj)    \
          SMTG_OVERRIDE {                                                                     \
        const auto iid = _iid;                                                                \
        (void)iid;
#  endif
#endif
