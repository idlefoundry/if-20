# The IF-20 as a VST3 plug-in: clap-wrapper's MIT VST3 wrapper around the CLAP bundle,
# built against Steinberg's MIT-licensed VST3 SDK 3.8+ (zero GPLv3 vst3-sys).
#
# Configure with either a local Steinberg VST3 SDK 3.8+ checkout (-DVST3_SDK_ROOT=/path/to/vst3sdk)
# or -DCLAP_WRAPPER_DOWNLOAD_DEPENDENCIES=ON, plus -DIF20_VERSION=<ver> (and -DIF20_CLAP=<path>
# on macOS to embed the CLAP inside the .vst3 bundle).
cmake_minimum_required(VERSION 3.27)
if(APPLE)
    set(CMAKE_OSX_DEPLOYMENT_TARGET 11.0 CACHE STRING "")
endif()
set(CMAKE_CXX_STANDARD 17)

set(IF20_VERSION "0.1.0" CACHE STRING "IF-20 version")
project(if20-vst3 VERSION ${IF20_VERSION} LANGUAGES C CXX)

get_filename_component(IF20_THIRD_PARTY "${CMAKE_CURRENT_LIST_DIR}/../../../../third_party" ABSOLUTE)
set(CLAP_WRAPPER_ROOT "${IF20_THIRD_PARTY}/clap-wrapper" CACHE PATH "clap-wrapper's sources")
set(CLAP_SDK_ROOT "${IF20_THIRD_PARTY}/clap" CACHE PATH "the CLAP headers")
set(VST3_SDK_ROOT "" CACHE PATH "Steinberg VST3 SDK 3.8+ (MIT) checkout")

add_subdirectory(${CLAP_WRAPPER_ROOT} clap-wrapper EXCLUDE_FROM_ALL)

add_library(if20-vst3 MODULE)
set(IF20_VST3_ARGS
    TARGET if20-vst3
    OUTPUT_NAME "IF-20"
    SUPPORTS_ALL_NOTE_EXPRESSIONS TRUE
    # Hex encoding of b"IdleFoundryIF20!" (legacy VST3 class ID preserved)
    SINGLE_PLUGIN_TUID "49646C65466F756E6472794946323021"
    BUNDLE_IDENTIFIER "com.idlefoundry.if-20.vst3"
    BUNDLE_VERSION "${IF20_VERSION}"
)
if(APPLE AND DEFINED IF20_CLAP)
    list(APPEND IF20_VST3_ARGS MACOS_EMBEDDED_CLAP_LOCATION "${IF20_CLAP}")
endif()
target_add_vst3_wrapper(${IF20_VST3_ARGS})
