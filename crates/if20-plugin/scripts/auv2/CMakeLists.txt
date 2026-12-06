# The IF-20 as an Audio Unit (version 2) for macOS: clap-wrapper's AUv2 wrapper around the
# CLAP bundle, which goes inside it, so that the component plays the CLAP it was built with.
# Built by crates/if20-plugin/scripts/package-macos.sh, which passes IF20_CLAP (the CLAP
# bundle to wrap) and IF20_VERSION (Cargo.toml's).
# 3.27: clap-wrapper sets policy CMP0149, which older CMake does not know.
cmake_minimum_required(VERSION 3.27)
set(CMAKE_OSX_DEPLOYMENT_TARGET 11.0 CACHE STRING "")
set(CMAKE_CXX_STANDARD 17)

project(if20-auv2 VERSION ${IF20_VERSION} LANGUAGES C CXX OBJC OBJCXX)

# The wrapper and the SDKs it builds against are vendored in the repository's third_party/
# (third_party/README.md), so a fresh clone or a CI runner needs nothing beside it. Each can
# still be pointed elsewhere with -D<name>=<path>.
get_filename_component(IF20_THIRD_PARTY "${CMAKE_CURRENT_LIST_DIR}/../../../../third_party" ABSOLUTE)
set(CLAP_WRAPPER_ROOT "${IF20_THIRD_PARTY}/clap-wrapper" CACHE PATH "clap-wrapper's sources")
set(CLAP_SDK_ROOT "${IF20_THIRD_PARTY}/clap" CACHE PATH "the CLAP headers")
set(AUDIOUNIT_SDK_ROOT "${IF20_THIRD_PARTY}/AudioUnitSDK" CACHE PATH "Apple's AudioUnitSDK")

if(NOT DEFINED IF20_CLAP)
    message(FATAL_ERROR "if20-auv2: IF20_CLAP is not set (package-macos.sh sets it)")
endif()
foreach(v CLAP_WRAPPER_ROOT CLAP_SDK_ROOT AUDIOUNIT_SDK_ROOT)
    if(NOT EXISTS "${${v}}/CMakeLists.txt" AND NOT EXISTS "${${v}}/include")
        message(FATAL_ERROR "if20-auv2: ${v} (${${v}}) does not hold the vendored sources")
    endif()
endforeach()

add_subdirectory(${CLAP_WRAPPER_ROOT} clap-wrapper EXCLUDE_FROM_ALL)

add_library(if20-auv2 MODULE)
target_add_auv2_wrapper(
    TARGET if20-auv2
    OUTPUT_NAME "IF-20"
    BUNDLE_IDENTIFIER "com.idlefoundry.if-20.component"
    BUNDLE_VERSION "${IF20_VERSION}"
    MANUFACTURER_NAME "Idle Foundry"
    MANUFACTURER_CODE "IdlF"
    SUBTYPE_CODE "IF20"
    INSTRUMENT_TYPE "aumu"
    MACOS_EMBEDDED_CLAP_LOCATION "${IF20_CLAP}"
)
